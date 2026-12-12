//! Live hooks on functions compiled into the test (Windows, or Wine as the
//! cargo runner). The targets are naked functions so their prologues are
//! exactly the instructions under test, whatever the optimizer does.

use std::arch::naked_asm;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

type Fn1 = extern "C" fn(u64) -> u64;

static DATA: u64 = 0x1234;

/// `mov rax,[rip+DATA]; add rax,rcx; ret`: RIP-relative first instruction.
#[unsafe(naked)]
extern "C" fn rip_fn(_x: u64) -> u64 {
    naked_asm!(
        "mov rax, qword ptr [rip + {d}]",
        "add rax, rcx",
        "ret",
        d = sym DATA,
    )
}

/// `test rcx,rcx; jz short; lea rax,[rcx+1]; ret; mov eax,42; ret`.
#[unsafe(naked)]
extern "C" fn jcc_fn(_x: u64) -> u64 {
    naked_asm!(
        "test rcx, rcx",
        "jz 2f",
        "lea rax, [rcx + 1]",
        "ret",
        "2:",
        "mov eax, 42",
        "ret",
    )
}

extern "C" fn triple(x: u64) -> u64 {
    x * 3
}

/// `sub rsp,40; call triple; add rax,7; add rsp,40; ret`: a call in the
/// copied range, returning into the trampoline.
#[unsafe(naked)]
extern "C" fn call_fn(_x: u64) -> u64 {
    naked_asm!(
        "sub rsp, 40",
        "call {t}",
        "add rax, 7",
        "add rsp, 40",
        "ret",
        t = sym triple,
    )
}

/// 15 bytes of plain instructions before `ret`: room for the 14-byte jump.
#[unsafe(naked)]
extern "C" fn long_fn(_x: u64) -> u64 {
    naked_asm!(
        "mov rax, rcx",
        "add rax, 0x11111",
        "add rax, 0x22222",
        "ret",
    )
}

/// `mov eax,5; ret`, for byte patches of the immediate.
#[unsafe(naked)]
extern "C" fn five() -> u32 {
    naked_asm!("mov eax, 5", "ret")
}

/// Calls through a pointer the optimizer can't see through.
fn call(f: usize, x: u64) -> u64 {
    let f: Fn1 = unsafe { std::mem::transmute(std::hint::black_box(f)) };
    f(x)
}

fn addr(f: Fn1) -> usize {
    f as usize
}

/// Detours a function and checks hook, trampoline, disable, re-enable and
/// drop. `detour` adds 1000 to what the original returns.
fn exercise(target: usize, orig: &'static AtomicUsize, detour: Fn1, far: bool, x: u64, want: u64) {
    let before = sys::read(target, 16).unwrap();
    assert_eq!(call(target, x), want);
    let mut set = HookSet::new("test");
    let tramp = unsafe { set.detour_with(target, addr(detour), far) }.unwrap();
    orig.store(tramp, Ordering::SeqCst);
    // The trampoline works before enable, and nothing is written yet.
    assert_eq!(call(tramp, x), want);
    assert_eq!(sys::read(target, 16).unwrap(), before);

    set.enable().unwrap();
    assert!(set.is_enabled());
    let first = sys::read(target, 1).unwrap()[0];
    assert_eq!(first, if far { 0xFF } else { 0xE9 });
    assert_eq!(call(target, x), want + 1000);
    assert_eq!(call(tramp, x), want);

    set.disable().unwrap();
    assert_eq!(sys::read(target, 16).unwrap(), before);
    assert_eq!(call(target, x), want);

    set.enable().unwrap();
    assert_eq!(call(target, x), want + 1000);
    drop(set);
    assert_eq!(sys::read(target, 16).unwrap(), before);
    assert_eq!(call(target, x), want);
}

macro_rules! detour_fn {
    ($name:ident, $orig:ident) => {
        static $orig: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn $name(x: u64) -> u64 {
            call($orig.load(Ordering::SeqCst), x) + 1000
        }
    };
}

detour_fn!(rip_detour, RIP_ORIG);
detour_fn!(jcc_detour, JCC_ORIG);
detour_fn!(call_detour, CALL_ORIG);
detour_fn!(long_detour, LONG_ORIG);

#[test]
fn detour_rip_relative_prologue() {
    exercise(addr(rip_fn), &RIP_ORIG, rip_detour, false, 1, 0x1235);
}

#[test]
fn detour_short_jcc_prologue() {
    exercise(addr(jcc_fn), &JCC_ORIG, jcc_detour, false, 0, 42);
    exercise(addr(jcc_fn), &JCC_ORIG, jcc_detour, false, 9, 10);
}

#[test]
fn detour_call_in_prologue() {
    exercise(addr(call_fn), &CALL_ORIG, call_detour, false, 5, 22);
}

#[test]
fn detour_with_fourteen_byte_jump() {
    exercise(
        addr(long_fn),
        &LONG_ORIG,
        long_detour,
        true,
        1,
        1 + 0x11111 + 0x22222,
    );
}

#[test]
fn patch_and_busy() {
    let f = five as extern "C" fn() -> u32 as usize;
    let five = |f: usize| -> u32 {
        let f: extern "C" fn() -> u32 = unsafe { std::mem::transmute(std::hint::black_box(f)) };
        f()
    };
    let mut a = HookSet::new("a");
    unsafe { a.patch(f + 1, &[9]) }.unwrap();
    assert_eq!(five(f), 5);
    a.enable().unwrap();
    assert_eq!(five(f), 9);

    // Another set can't touch the same bytes.
    let mut b = HookSet::new("b");
    assert!(matches!(
        unsafe { b.patch(f + 1, &[7, 0]) },
        Err(HookError::Busy(_))
    ));
    assert!(matches!(unsafe { b.detour(f, f) }, Err(HookError::Busy(_))));

    a.disable().unwrap();
    assert_eq!(five(f), 5);
    // Registering while enabled writes at once.
    a.enable().unwrap();
    unsafe { a.patch(f + 2, &[1]) }.unwrap();
    assert_eq!(five(f), 9 + 256);
    drop(a);
    assert_eq!(five(f), 5);
    // Claims are released with the set.
    unsafe { b.patch(f + 1, &[7]) }.unwrap();
}

/// `mov rax, rcx; add rax, 3; ret` with room for a 5-byte jump.
#[unsafe(naked)]
extern "C" fn panicky_fn(_x: u64) -> u64 {
    naked_asm!("mov rax, rcx", "add rax, 3", "ret")
}

static PANICKY_ORIG: AtomicUsize = AtomicUsize::new(0);

/// A detour whose mod panics on odd inputs: the guard falls back to the
/// original and the mod stays off.
extern "C" fn panicky_detour(x: u64) -> u64 {
    let orig = || call(PANICKY_ORIG.load(Ordering::SeqCst), x);
    crate::guard::call_or(
        "hook-test-panicky",
        || {
            assert!(x.is_multiple_of(2), "odd input");
            orig() * 10
        },
        orig,
    )
}

#[test]
fn panicking_detour_falls_back_to_original() {
    let target = addr(panicky_fn);
    let mut set = HookSet::new("hook-test-panicky");
    let t = unsafe { set.detour(target, addr(panicky_detour)) }.unwrap();
    PANICKY_ORIG.store(t, Ordering::SeqCst);
    set.enable().unwrap();
    assert_eq!(call(target, 2), 50);
    assert_eq!(call(target, 3), 6);
    assert!(crate::guard::is_failed("hook-test-panicky"));
    assert_eq!(call(target, 2), 5);
}

/// `mov rax, rcx; nop x4; ret`, re-hooked by "other software" while ours is
/// on: disable keeps their jump and bypasses our detour.
#[unsafe(naked)]
extern "C" fn rehooked_fn(_x: u64) -> u64 {
    naked_asm!("mov rax, rcx", "nop", "nop", "nop", "nop", "ret")
}

detour_fn!(rehook_detour, REHOOK_ORIG);
detour_fn!(foreign_detour, FOREIGN_ORIG);

#[test]
fn foreign_hook_on_top_is_left_in_place() {
    let target = addr(rehooked_fn);
    let before = sys::read(target, 16).unwrap();
    let mut ours = HookSet::new("ours");
    REHOOK_ORIG.store(
        unsafe { ours.detour(target, addr(rehook_detour)) }.unwrap(),
        Ordering::SeqCst,
    );
    ours.enable().unwrap();
    assert_eq!(call(target, 1), 1001);

    // Simulate a foreign hooker: relocate our jump into its own trampoline
    // and write its own jump at the target.
    let code = sys::read_code(target, 64).unwrap();
    let slot = sys::alloc_slot(Some(target)).unwrap().unwrap();
    let ft = slot + RELAY_LEN;
    let r = x64::relocate(&code, target as u64, ft as u64, 5).unwrap();
    let mut bytes = relay_bytes(addr(foreign_detour)).to_vec();
    bytes.extend_from_slice(&r.code);
    unsafe { sys::write(slot, &bytes) }.unwrap();
    FOREIGN_ORIG.store(ft, Ordering::SeqCst);
    let fj = x64::jmp_rel32(target as u64, slot as u64).unwrap();
    unsafe { sys::write(target, &fj) }.unwrap();
    assert_eq!(call(target, 1), 2001);

    // Ours goes away, theirs stays.
    ours.disable().unwrap();
    assert_eq!(sys::read(target, 5).unwrap(), fj);
    assert_eq!(call(target, 1), 1001);
    assert!(matches!(ours.enable(), Err(HookError::Busy(_))));
    drop(ours);
    unsafe { sys::write(target, &before[..5]) }.unwrap();
    assert_eq!(call(target, 1), 1);
}

/// `mov eax, 5; ret`: 6 bytes, enough for 5-byte jump, not the 14-byte one.
#[unsafe(naked)]
extern "C" fn short_fn() -> u32 {
    naked_asm!("mov eax, 5", "ret")
}

#[test]
fn refuses_too_short_function() {
    let mut set = HookSet::new("short");
    let f = short_fn as extern "C" fn() -> u32 as usize;
    let r = unsafe { set.detour_with(f, addr(rip_detour), true) };
    assert!(matches!(r, Err(HookError::Relocate(_))), "{r:?}");
}

/// `mov rax, rcx; add rax, 0x11111; add rax, 0x22222; ret`, for the shared
/// hook test (the original returns x + 0x33333).
#[unsafe(naked)]
extern "C" fn shared_fn(_x: u64) -> u64 {
    naked_asm!(
        "mov rax, rcx",
        "add rax, 0x11111",
        "add rax, 0x22222",
        "ret",
    )
}

fn shared_outer(mut a: crate::shared::Args, next: crate::shared::Next) -> u64 {
    a[0] *= 2;
    next(a) + 1
}

fn shared_inner(a: crate::shared::Args, next: crate::shared::Next) -> u64 {
    next(a) + 100
}

#[test]
fn shared_point_chains_two_sets() {
    use crate::shared::{Point, TEST_ADDRESS, subscribers};
    let target = addr(shared_fn);
    let before = sys::read(target, 16).unwrap();
    TEST_ADDRESS[Point::MonsterKilled as usize].store(target, Ordering::SeqCst);
    assert_eq!(call(target, 1), 0x33334);

    let mut a = HookSet::new("shared-test-a");
    let mut b = HookSet::new("shared-test-b");
    a.shared(Point::MonsterKilled, shared_outer).unwrap();
    // Registering writes nothing; the point is installed on enable.
    assert_eq!(sys::read(target, 16).unwrap(), before);
    a.enable().unwrap();
    assert_eq!(call(target, 1), 0x33335 + 1);
    // A second set on the same function: no Busy, the chains stack.
    b.shared(Point::MonsterKilled, shared_inner).unwrap();
    b.enable().unwrap();
    assert_eq!(
        subscribers(Point::MonsterKilled),
        ["shared-test-a", "shared-test-b"]
    );
    assert_eq!(call(target, 1), 0x33335 + 100 + 1);

    // A plain detour on the point's function is refused.
    let mut c = HookSet::new("shared-test-c");
    assert!(matches!(
        unsafe { c.detour(target, addr(shared_fn)) },
        Err(HookError::Busy(_))
    ));

    a.disable().unwrap();
    assert_eq!(call(target, 1), 0x33334 + 100);
    // Subscribing to an enabled set goes live at once.
    b.shared(Point::MonsterKilled, shared_outer).unwrap();
    assert_eq!(call(target, 1), 0x33335 + 1 + 100);
    drop(b);
    assert!(subscribers(Point::MonsterKilled).is_empty());
    // The detour stays in and only calls the original.
    assert_eq!(call(target, 1), 0x33334);
    drop(a);
}

/// `sum(i * arg_i)` over eight integer arguments, the last four read from
/// the stack (`[rsp+0x28]`..`[rsp+0x40]`): any argument lost, moved or
/// changed shows in the result. No RIP-relative or branch instruction in
/// the first bytes.
#[unsafe(naked)]
extern "C" fn eight_fn(
    _a: u64,
    _b: u64,
    _c: u64,
    _d: u64,
    _e: u64,
    _f: u64,
    _g: u64,
    _h: u64,
) -> u64 {
    naked_asm!(
        "mov rax, rcx",
        "lea rax, [rax + rdx * 2]",
        "imul r8, r8, 3",
        "add rax, r8",
        "lea rax, [rax + r9 * 4]",
        "mov r10, qword ptr [rsp + 0x28]",
        "imul r10, r10, 5",
        "add rax, r10",
        "mov r10, qword ptr [rsp + 0x30]",
        "imul r10, r10, 6",
        "add rax, r10",
        "mov r10, qword ptr [rsp + 0x38]",
        "imul r10, r10, 7",
        "add rax, r10",
        "mov r10, qword ptr [rsp + 0x40]",
        "shl r10, 3",
        "add rax, r10",
        "ret",
    )
}

type Fn8 = extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64) -> u64;

fn call8(f: usize, a: [u64; 8]) -> u64 {
    let f: Fn8 = unsafe { std::mem::transmute(std::hint::black_box(f)) };
    f(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7])
}

fn eight_want(a: [u64; 8]) -> u64 {
    a.iter().zip(1..).map(|(x, i)| x * i).sum()
}

/// Seen by [`eight_seen`]: the arguments it got.
static EIGHT_SEEN: std::sync::Mutex<Option<crate::shared::Args>> = std::sync::Mutex::new(None);

fn eight_seen(a: crate::shared::Args, next: crate::shared::Next) -> u64 {
    *EIGHT_SEEN.lock().unwrap() = Some(a);
    next(a)
}

/// Changes the 7th argument, a stack one.
fn eight_stack_arg(mut a: crate::shared::Args, next: crate::shared::Next) -> u64 {
    a[6] += 100;
    next(a)
}

#[test]
fn shared_point_passes_eight_args() {
    use crate::shared::{Point, TEST_ADDRESS};
    let target = addr8();
    let args = [
        3,
        1 << 8,
        5 << 16,
        7 << 24,
        11 << 32,
        13 << 40,
        17 << 44,
        19 << 48,
    ];
    let want = eight_want(args);
    assert_eq!(call8(target, args), want);
    TEST_ADDRESS[Point::MeleeAttack as usize].store(target, Ordering::SeqCst);

    let mut a = HookSet::new("shared-eight-a");
    a.shared(Point::MeleeAttack, eight_seen).unwrap();
    a.enable().unwrap();
    // The chain sees all eight, and the game's function gets them.
    assert_eq!(call8(target, args), want);
    assert_eq!(
        EIGHT_SEEN.lock().unwrap().take(),
        Some(args.map(|x| x as usize))
    );

    // A callback outside it changes a stack argument; the inner callback
    // and the function see the new value.
    let mut b = HookSet::new("shared-eight-b");
    b.shared(Point::MeleeAttack, eight_stack_arg).unwrap();
    drop(a);
    let mut a = HookSet::new("shared-eight-a");
    a.shared(Point::MeleeAttack, eight_seen).unwrap();
    b.enable().unwrap();
    a.enable().unwrap();
    assert_eq!(
        crate::shared::subscribers(Point::MeleeAttack),
        ["shared-eight-b", "shared-eight-a"]
    );
    assert_eq!(call8(target, args), want + 7 * 100);
    let mut changed = args;
    changed[6] += 100;
    assert_eq!(
        EIGHT_SEEN.lock().unwrap().take(),
        Some(changed.map(|x| x as usize))
    );
    drop(a);
    drop(b);
    assert_eq!(call8(target, args), want);
}

fn addr8() -> usize {
    eight_fn as Fn8 as usize
}

/// `mov rax, rcx; add rax, 0x11111; add rax, 0x22222; ret`: a one-argument
/// point.
#[unsafe(naked)]
extern "C" fn one_arg_fn(_x: u64) -> u64 {
    naked_asm!(
        "mov rax, rcx",
        "add rax, 0x11111",
        "add rax, 0x22222",
        "ret",
    )
}

/// Calls `target(x)` with sentinels in its own frame right above the
/// callee's home area (where the callee's 5th to 12th stack arguments would
/// be), then copies those eight qwords to `out[0..8]` and the result to
/// `out[8]`.
#[unsafe(naked)]
extern "C" fn sentinel_caller(_target: usize, _x: u64, _out: *mut u64) {
    naked_asm!(
        "push rbx",
        "sub rsp, 0x60",
        "mov rbx, r8",
        "mov qword ptr [rsp + 0x20], 0x5a5a0001",
        "mov qword ptr [rsp + 0x28], 0x5a5a0002",
        "mov qword ptr [rsp + 0x30], 0x5a5a0003",
        "mov qword ptr [rsp + 0x38], 0x5a5a0004",
        "mov qword ptr [rsp + 0x40], 0x5a5a0005",
        "mov qword ptr [rsp + 0x48], 0x5a5a0006",
        "mov qword ptr [rsp + 0x50], 0x5a5a0007",
        "mov qword ptr [rsp + 0x58], 0x5a5a0008",
        "mov rax, rcx",
        "mov rcx, rdx",
        "call rax",
        "mov qword ptr [rbx + 0x40], rax",
        "mov rax, qword ptr [rsp + 0x20]",
        "mov qword ptr [rbx], rax",
        "mov rax, qword ptr [rsp + 0x28]",
        "mov qword ptr [rbx + 0x08], rax",
        "mov rax, qword ptr [rsp + 0x30]",
        "mov qword ptr [rbx + 0x10], rax",
        "mov rax, qword ptr [rsp + 0x38]",
        "mov qword ptr [rbx + 0x18], rax",
        "mov rax, qword ptr [rsp + 0x40]",
        "mov qword ptr [rbx + 0x20], rax",
        "mov rax, qword ptr [rsp + 0x48]",
        "mov qword ptr [rbx + 0x28], rax",
        "mov rax, qword ptr [rsp + 0x50]",
        "mov qword ptr [rbx + 0x30], rax",
        "mov rax, qword ptr [rsp + 0x58]",
        "mov qword ptr [rbx + 0x38], rax",
        "add rsp, 0x60",
        "pop rbx",
        "ret",
    )
}

/// What a callback on the one-argument point sees past the first argument.
static ONE_SEEN: std::sync::Mutex<Option<crate::shared::Args>> = std::sync::Mutex::new(None);

fn one_arg_cb(a: crate::shared::Args, next: crate::shared::Next) -> u64 {
    *ONE_SEEN.lock().unwrap() = Some(a);
    next(a) + 1
}

#[test]
fn shared_point_leaves_short_callers_frame_alone() {
    use crate::shared::{Point, TEST_ADDRESS};
    let target = one_arg_fn as Fn1 as usize;
    let caller: extern "C" fn(usize, u64, *mut u64) = std::hint::black_box(sentinel_caller);
    let sentinels: Vec<u64> = (1..=8).map(|i| 0x5a5a_0000 + i).collect();
    let mut out = [0u64; 9];
    caller(target, 1, out.as_mut_ptr());
    assert_eq!(out[..8], sentinels[..]);
    assert_eq!(out[8], 0x33334);

    TEST_ADDRESS[Point::PaySkillCost as usize].store(target, Ordering::SeqCst);
    let mut a = HookSet::new("shared-one-a");
    a.shared(Point::PaySkillCost, one_arg_cb).unwrap();
    a.enable().unwrap();
    let mut out = [0u64; 9];
    caller(target, 1, out.as_mut_ptr());
    // Through the point: the result, and the caller's frame untouched.
    assert_eq!(out[8], 0x33335);
    assert_eq!(out[..8], sentinels[..]);
    // The stack "arguments" the detour read are the caller's first four
    // slots (garbage for a one-argument function, here the sentinels).
    let seen = ONE_SEEN.lock().unwrap().take().unwrap();
    assert_eq!(seen[0], 1);
    assert_eq!(
        seen[4..].iter().map(|&x| x as u64).collect::<Vec<_>>(),
        sentinels[..4]
    );
    drop(a);
}

extern "C" fn plus_two(x: u64) -> u64 {
    x + 2
}

/// `sub rsp,40; call plus_two; add rsp,40; ret`: the call at +4 is the site.
#[unsafe(naked)]
extern "C" fn caller_fn(_x: u64) -> u64 {
    naked_asm!(
        "sub rsp, 40",
        "call {t}",
        "add rsp, 40",
        "ret",
        t = sym plus_two,
    )
}

static SITE_ORIG: AtomicUsize = AtomicUsize::new(0);

/// Multiplies what the original call returns by 10.
extern "C" fn site_detour(x: u64) -> u64 {
    call(SITE_ORIG.load(Ordering::SeqCst), x) * 10
}

detour_fn!(head_detour, HEAD_ORIG);

/// A call-site hook: the call goes to the detour, the callee's bytes never
/// change, and another set's detour on the callee's head still runs.
#[test]
fn call_site_hook_leaves_the_callee_alone() {
    let caller = addr(caller_fn);
    let callee = addr(plus_two);
    let site = caller + 4;
    let caller_before = sys::read(caller, 16).unwrap();
    let callee_before = sys::read(callee, 16).unwrap();
    assert_eq!(call(caller, 1), 3);

    let mut set = HookSet::new("site");
    // Not a call: refused.
    assert!(matches!(
        unsafe { set.call_site(caller, addr(site_detour)) },
        Err(HookError::Relocate(_))
    ));
    let orig = unsafe { set.call_site(site, addr(site_detour)) }.unwrap();
    assert_eq!(orig, callee);
    SITE_ORIG.store(orig, Ordering::SeqCst);
    assert_eq!(sys::read(caller, 16).unwrap(), caller_before);

    set.enable().unwrap();
    assert_eq!(call(caller, 1), 30);
    assert_eq!(sys::read(callee, 16).unwrap(), callee_before);
    // Direct calls of the callee are untouched.
    assert_eq!(call(callee, 1), 3);

    // Another mod detours the callee's head: both run, theirs inside ours.
    let mut head = HookSet::new("head");
    HEAD_ORIG.store(
        unsafe { head.detour(callee, addr(head_detour)) }.unwrap(),
        Ordering::SeqCst,
    );
    head.enable().unwrap();
    assert_eq!(call(caller, 1), 10030);
    // The site is claimed.
    let mut other = HookSet::new("other");
    assert!(matches!(
        unsafe { other.call_site(site, addr(site_detour)) },
        Err(HookError::Busy(_))
    ));

    set.disable().unwrap();
    assert_eq!(sys::read(caller, 16).unwrap(), caller_before);
    assert_eq!(call(caller, 1), 1003);
    drop(head);
    assert_eq!(call(caller, 1), 3);

    // Claims go with the set. Registered while enabled: written at once;
    // dropped: restored.
    drop(set);
    let mut late = HookSet::new("late");
    late.enable().unwrap();
    unsafe { late.call_site(site, addr(site_detour)) }.unwrap();
    assert_eq!(call(caller, 1), 30);
    drop(late);
    assert_eq!(sys::read(caller, 16).unwrap(), caller_before);
    assert_eq!(call(caller, 1), 3);
}
