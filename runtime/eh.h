// eh.h — C++ exceptions of the game travel as this host exception; rt_land decides with the game's own tables.
#pragma once
struct GuestThrow { u64 obj; };          // address of the thrown object in the game's memory
extern "C" int rt_land(C *c, GuestThrow &e, u64 lsda, u64 action);   // 1 = this function handles it: x0 = object, x1 = selector
