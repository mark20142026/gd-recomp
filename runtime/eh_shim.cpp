// eh_shim.cpp — the only hand-written C++: Rust can neither throw nor catch C++ exceptions.
#include "rt.h"
#include "eh.h"
#include <cxxabi.h>
#include <exception>
#include <typeinfo>
extern "C" {
#ifdef __wasm__
#include <setjmp.h>
[[noreturn]] void eh_throw(u64 object) { throw GuestThrow{ object }; }
[[noreturn]] void eh_longjmp(void *b, int v) { longjmp(*(jmp_buf *)b, v); }
int eh_jmpbuf_size() { return sizeof(jmp_buf); }
#else
void hostcall(C *c, void *fn);
u64 rt_host_exception(u64 object, u64 type);      // Rust: note an exception of a system library, returns its object
[[noreturn]] void eh_throw(u64 object) { throw GuestThrow{ object }; }
// Calls a system function; what it throws becomes an exception of the game.
void eh_hostcall(C *c, void *fn) {
    try { hostcall(c, fn); }
    catch (GuestThrow &) { throw; }
    catch (...) {
        auto *keep = new std::exception_ptr(std::current_exception());   // stays alive: such errors are rare
        throw GuestThrow{ rt_host_exception(*(u64 *)keep, (u64)abi::__cxa_current_exception_type()) };
    }
}
#endif
// Calls into the game from the very outside; returns the object nobody caught, or 0.
u64 eh_run(C *c, u64 target) { try { call_indirect(c, target); return 0; } catch (GuestThrow &e) { return e.obj; } }
}
