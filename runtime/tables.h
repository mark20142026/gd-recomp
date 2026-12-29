// tables.h — what the converter knows about the program (build/gen/tables.c)
#pragma once
#include "rt.h"
typedef struct { u32 at; i64 add; const char *sym; } Bind;
#ifdef __cplusplus
extern "C" {
#endif
extern const u32 FN_COUNT, FN_OFF[], MAIN, INITS[];
extern void (*const FN[])(C *);
extern const char *const IMPORTS[], *const FN_NAME[];
extern const Bind BINDS[], EXPORTS[];
extern const u32 MODULES[][4];   // code start, code end, data start, data end
#ifdef __cplusplus
}
#endif
