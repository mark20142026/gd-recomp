# Geometry Dash 2.2091 (arm64) Import Surface — 576 Total

| Library | Count | Strategy |
|---|---:|---|
| `libc++` | 152 | Emscripten libc++ / thin ABI shim (guest-arena `std::string`, exceptions, RTTI, locale, mutex) |
| `libSystem` | 131 | Emscripten libc/libm + `CCCrypt` (AES-256-ECB), virtual FS, pthreads/clock/malloc |
| `OpenGL` | 92 | Direct 1:1 WebGL2 bridge (pure shader pipeline, no fixed-function `glBegin`) |
| `libfmod` | 66 | Stub first → Web Audio backend (MP3/OGG, loop points, pitch, volume, DSP clock) |
| `AppKit` | 29 | Thin JS/Canvas shell (window, pasteboard, cursor, font/text rendering, panels stub) |
| `CoreGraphics` | 19 | 2D Canvas bitmap/image context + cursor/event shims |
| `libobjc` | 17 | Minimal C ObjC dispatcher covering 8 classes & 258 selectors |
| `CoreFoundation` | 13 | Lightweight C structs (`CFUUID`, `NSArray`/`NSDictionary`/`NSData`/`NSUserDefaults`) |
| `Foundation` | 13 | `NSString`, `NSBundle` (virtual `/Resources`), `NSFileManager`, `NSLog`, `NSThread` |
| `libz` | 11 | Emscripten zlib (`-sUSE_ZLIB=1`) |
| `libsteam_api` | 8 | Offline no-op stub (8 functions) |
| `libcurl` | 8 | Browser `fetch` via Cloudflare Worker `/relay/*` (8 functions) |
| `libsqlite3` | 8 | Emscripten sqlite3 or minimal stub (8 functions) |
| `CoreVideo` | 7 | `CVDisplayLink` → `requestAnimationFrame` with snapped timestep pacing |
| `ImageIO` | 2 | PNG/JPG decode (browser `createImageBitmap`/stb_image, 2 functions) |

## AppKit (29)

- `_NSApp`
- `_NSApplicationMain`
- `_NSFontAttributeName`
- `_NSForegroundColorAttributeName`
- `_NSParagraphStyleAttributeName`
- `_NSPasteboardTypeString`
- `_NSStringPboardType`
- `_OBJC_CLASS_$_NSAlert`
- `_OBJC_CLASS_$_NSApplication`
- `_OBJC_CLASS_$_NSBitmapImageRep`
- `_OBJC_CLASS_$_NSColor`
- `_OBJC_CLASS_$_NSFont`
- `_OBJC_CLASS_$_NSFontManager`
- `_OBJC_CLASS_$_NSGraphicsContext`
- `_OBJC_CLASS_$_NSImage`
- `_OBJC_CLASS_$_NSMutableParagraphStyle`
- `_OBJC_CLASS_$_NSOpenGLPixelFormat`
- `_OBJC_CLASS_$_NSOpenGLView`
- `_OBJC_CLASS_$_NSOpenPanel`
- `_OBJC_CLASS_$_NSParagraphStyle`
- `_OBJC_CLASS_$_NSPasteboard`
- `_OBJC_CLASS_$_NSSavePanel`
- `_OBJC_CLASS_$_NSScreen`
- `_OBJC_CLASS_$_NSTextField`
- `_OBJC_CLASS_$_NSWindow`
- `_OBJC_CLASS_$_NSWorkspace`
- `_OBJC_METACLASS_$_NSOpenGLView`
- `_OBJC_METACLASS_$_NSTextField`
- `_OBJC_METACLASS_$_NSWindow`

## CoreFoundation (13)

- `_CFRelease`
- `_CFUUIDCreate`
- `_CFUUIDCreateString`
- `_NSLocaleLanguageCode`
- `_OBJC_CLASS_$_NSArray`
- `_OBJC_CLASS_$_NSData`
- `_OBJC_CLASS_$_NSDictionary`
- `_OBJC_CLASS_$_NSLocale`
- `_OBJC_CLASS_$_NSMutableArray`
- `_OBJC_CLASS_$_NSMutableDictionary`
- `_OBJC_CLASS_$_NSURL`
- `_OBJC_CLASS_$_NSUserDefaults`
- `___CFConstantStringClassReference`

## CoreGraphics (19)

- `_CGBitmapContextCreate`
- `_CGColorSpaceCreateDeviceRGB`
- `_CGColorSpaceRelease`
- `_CGContextClearRect`
- `_CGContextDrawImage`
- `_CGContextRelease`
- `_CGContextTranslateCTM`
- `_CGDisplayHideCursor`
- `_CGDisplayShowCursor`
- `_CGEventCreate`
- `_CGEventCreateMouseEvent`
- `_CGEventGetLocation`
- `_CGEventPost`
- `_CGEventSetType`
- `_CGImageGetAlphaInfo`
- `_CGImageGetBitsPerComponent`
- `_CGImageGetColorSpace`
- `_CGImageGetHeight`
- `_CGImageGetWidth`

## CoreVideo (7)

- `_CVDisplayLinkCreateWithActiveCGDisplays`
- `_CVDisplayLinkIsRunning`
- `_CVDisplayLinkRelease`
- `_CVDisplayLinkSetCurrentCGDisplayFromOpenGLContext`
- `_CVDisplayLinkSetOutputCallback`
- `_CVDisplayLinkStart`
- `_CVDisplayLinkStop`

## Foundation (13)

- `_NSLog`
- `_NSSearchPathForDirectoriesInDomains`
- `_OBJC_CLASS_$_NSAffineTransform`
- `_OBJC_CLASS_$_NSAttributedString`
- `_OBJC_CLASS_$_NSAutoreleasePool`
- `_OBJC_CLASS_$_NSBundle`
- `_OBJC_CLASS_$_NSCharacterSet`
- `_OBJC_CLASS_$_NSFileManager`
- `_OBJC_CLASS_$_NSMutableString`
- `_OBJC_CLASS_$_NSNumber`
- `_OBJC_CLASS_$_NSProcessInfo`
- `_OBJC_CLASS_$_NSString`
- `_OBJC_CLASS_$_NSThread`

## ImageIO (2)

- `_CGImageSourceCreateImageAtIndex`
- `_CGImageSourceCreateWithData`

## OpenGL (92)

- `_CGLLockContext`
- `_CGLUnlockContext`
- `_glActiveTexture`
- `_glAlphaFunc`
- `_glAttachShader`
- `_glBindAttribLocation`
- `_glBindBuffer`
- `_glBindFramebuffer`
- `_glBindRenderbuffer`
- `_glBindTexture`
- `_glBindVertexArrayAPPLE`
- `_glBlendEquation`
- `_glBlendFunc`
- `_glBufferData`
- `_glBufferSubData`
- `_glCheckFramebufferStatus`
- `_glClear`
- `_glClearColor`
- `_glClearDepth`
- `_glClearStencil`
- `_glCompileShader`
- `_glCompressedTexImage2D`
- `_glCreateProgram`
- `_glCreateShader`
- `_glDeleteBuffers`
- `_glDeleteFramebuffers`
- `_glDeleteProgram`
- `_glDeleteRenderbuffers`
- `_glDeleteShader`
- `_glDeleteTextures`
- `_glDeleteVertexArraysAPPLE`
- `_glDepthFunc`
- `_glDepthMask`
- `_glDisable`
- `_glDisableVertexAttribArray`
- `_glDrawArrays`
- `_glDrawElements`
- `_glEnable`
- `_glEnableVertexAttribArray`
- `_glFramebufferRenderbuffer`
- `_glFramebufferTexture2D`
- `_glGenBuffers`
- `_glGenFramebuffers`
- `_glGenRenderbuffers`
- `_glGenTextures`
- `_glGenVertexArraysAPPLE`
- `_glGenerateMipmap`
- `_glGetBooleanv`
- `_glGetError`
- `_glGetFloatv`
- `_glGetIntegerv`
- `_glGetProgramInfoLog`
- `_glGetProgramiv`
- `_glGetShaderInfoLog`
- `_glGetShaderSource`
- `_glGetShaderiv`
- `_glGetString`
- `_glGetUniformLocation`
- `_glIsEnabled`
- `_glLineWidth`
- `_glLinkProgram`
- `_glMapBuffer`
- `_glPixelStorei`
- `_glReadPixels`
- `_glRenderbufferStorage`
- `_glScissor`
- `_glShaderSource`
- `_glStencilFunc`
- `_glStencilMask`
- `_glStencilOp`
- `_glTexImage2D`
- `_glTexParameteri`
- `_glUniform1f`
- `_glUniform1i`
- `_glUniform2f`
- `_glUniform2fv`
- `_glUniform2i`
- `_glUniform2iv`
- `_glUniform3f`
- `_glUniform3fv`
- `_glUniform3i`
- `_glUniform3iv`
- `_glUniform4f`
- `_glUniform4fv`
- `_glUniform4i`
- `_glUniform4iv`
- `_glUniformMatrix3fv`
- `_glUniformMatrix4fv`
- `_glUnmapBuffer`
- `_glUseProgram`
- `_glVertexAttribPointer`
- `_glViewport`

## libSystem (131)

- `_CCCrypt`
- `__Block_object_assign`
- `__Block_object_dispose`
- `__DefaultRuneLocale`
- `__NSConcreteGlobalBlock`
- `__NSConcreteStackBlock`
- `__Unwind_Resume`
- `___assert_rtn`
- `___chkstk_darwin`
- `___cxa_atexit`
- `___error`
- `___exp10f`
- `___maskrune`
- `___memcpy_chk`
- `___sincosf_stret`
- `___stack_chk_fail`
- `___stack_chk_guard`
- `___stderrp`
- `___stdoutp`
- `___tolower`
- `___toupper`
- `__dispatch_main_q`
- `__tlv_atexit`
- `__tlv_bootstrap`
- `_abort`
- `_acos`
- `_acosf`
- `_asinf`
- `_atan2f`
- `_atanf`
- `_atof`
- `_atoi`
- `_atoll`
- `_bsearch`
- `_bzero`
- `_calloc`
- `_clock`
- `_closedir`
- `_cos`
- `_cosf`
- `_difftime`
- `_dispatch_async`
- `_dispatch_get_global_queue`
- `_dispatch_sync`
- `_exit`
- `_exp2f`
- `_expf`
- `_fclose`
- `_ferror`
- `_fflush`
- `_fgets`
- `_fmod`
- `_fmodf`
- `_fopen`
- `_fputs`
- `_fread`
- `_free`
- `_fseek`
- `_fseeko`
- `_ftell`
- `_ftello`
- `_ftime`
- `_fwrite`
- `_gettimeofday`
- `_gmtime`
- `_localtime`
- `_logf`
- `_longjmp`
- `_malloc`
- `_memchr`
- `_memcmp`
- `_memcpy`
- `_memmove`
- `_memset`
- `_memset_pattern16`
- `_mkdir`
- `_opendir`
- `_pow`
- `_powf`
- `_printf`
- `_pthread_cond_destroy`
- `_pthread_cond_init`
- `_pthread_cond_signal`
- `_pthread_cond_wait`
- `_pthread_create`
- `_pthread_mutex_destroy`
- `_pthread_mutex_init`
- `_pthread_mutex_lock`
- `_pthread_mutex_unlock`
- `_pthread_setspecific`
- `_putchar`
- `_puts`
- `_qsort`
- `_rand`
- `_readdir`
- `_realloc`
- `_remove`
- `_rename`
- `_setbuf`
- `_setjmp`
- `_sinf`
- `_snprintf`
- `_sprintf`
- `_srand`
- `_sscanf`
- `_stat`
- `_strcasecmp`
- `_strchr`
- `_strcmp`
- `_strcpy`
- `_strerror_r`
- `_strftime`
- `_strlen`
- `_strncmp`
- `_strncpy`
- `_strstr`
- `_strtod`
- `_strtok`
- `_strtol`
- `_strtoll`
- `_strtoul`
- `_strtoull`
- `_swprintf`
- `_system`
- `_tanf`
- `_time`
- `_umask`
- `_vfprintf`
- `_vsnprintf`
- `_wcslen`
- `dyld_stub_binder`

## libc++ (152)

- `__ZNKSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE2atEm`
- `__ZNKSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE4copyEPcmm`
- `__ZNKSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE4findEcm`
- `__ZNKSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE5rfindEcm`
- `__ZNKSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE7compareEPKc`
- `__ZNKSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE7compareEmmPKc`
- `__ZNKSt3__16locale9has_facetERNS0_2idE`
- `__ZNKSt3__16locale9use_facetERNS0_2idE`
- `__ZNKSt3__18ios_base6getlocEv`
- `__ZNKSt9exception4whatEv`
- `__ZNSt11logic_errorC2EPKc`
- `__ZNSt12length_errorD1Ev`
- `__ZNSt12out_of_rangeD1Ev`
- `__ZNSt13runtime_errorC1ERKNSt3__112basic_stringIcNS0_11char_traitsIcEENS0_9allocatorIcEEEE`
- `__ZNSt13runtime_errorD1Ev`
- `__ZNSt13runtime_erroraSERKS_`
- `__ZNSt20bad_array_new_lengthC1Ev`
- `__ZNSt20bad_array_new_lengthD1Ev`
- `__ZNSt3__111this_thread9sleep_forERKNS_6chrono8durationIxNS_5ratioILl1ELl1000000000EEEEE`
- `__ZNSt3__112__next_primeEm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE2atEm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE5eraseEmm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE6appendEPKc`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE6appendEPKcm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE6appendERKS5_mm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE6assignEPKc`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE6assignEPKcm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE6assignERKS5_mm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE6insertEmPKc`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE6insertEmPKcm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE6resizeEmc`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE7replaceEmmPKc`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE7replaceEmmPKcm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE7reserveEm`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEE9push_backEc`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEED1Ev`
- `__ZNSt3__112basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEEaSERKS5_`
- `__ZNSt3__112basic_stringIwNS_11char_traitsIwEENS_9allocatorIwEEE6resizeEmw`
- `__ZNSt3__113basic_istreamIcNS_11char_traitsIcEEE4readEPcl`
- `__ZNSt3__113basic_istreamIcNS_11char_traitsIcEEE5seekgENS_4fposI11__mbstate_tEE`
- `__ZNSt3__113basic_istreamIcNS_11char_traitsIcEEE5seekgExNS_8ios_base7seekdirE`
- `__ZNSt3__113basic_istreamIcNS_11char_traitsIcEEE5tellgEv`
- `__ZNSt3__113basic_istreamIcNS_11char_traitsIcEEE6sentryC1ERS3_b`
- `__ZNSt3__113basic_istreamIcNS_11char_traitsIcEEED0Ev`
- `__ZNSt3__113basic_istreamIcNS_11char_traitsIcEEED1Ev`
- `__ZNSt3__113basic_istreamIcNS_11char_traitsIcEEED2Ev`
- `__ZNSt3__113basic_istreamIcNS_11char_traitsIcEEErsERs`
- `__ZNSt3__113basic_istreamIwNS_11char_traitsIwEEE4readEPwl`
- `__ZNSt3__113basic_istreamIwNS_11char_traitsIwEEE5seekgENS_4fposI11__mbstate_tEE`
- `__ZNSt3__113basic_istreamIwNS_11char_traitsIwEEE5seekgExNS_8ios_base7seekdirE`
- `__ZNSt3__113basic_istreamIwNS_11char_traitsIwEEE5tellgEv`
- `__ZNSt3__113basic_ostreamIcNS_11char_traitsIcEEE5writeEPKcl`
- `__ZNSt3__113basic_ostreamIcNS_11char_traitsIcEEE6sentryC1ERS3_`
- `__ZNSt3__113basic_ostreamIcNS_11char_traitsIcEEE6sentryD1Ev`
- `__ZNSt3__113basic_ostreamIcNS_11char_traitsIcEEED0Ev`
- `__ZNSt3__113basic_ostreamIcNS_11char_traitsIcEEED1Ev`
- `__ZNSt3__113basic_ostreamIcNS_11char_traitsIcEEED2Ev`
- `__ZNSt3__113basic_ostreamIcNS_11char_traitsIcEEElsEf`
- `__ZNSt3__113basic_ostreamIcNS_11char_traitsIcEEElsEi`
- `__ZNSt3__113basic_ostreamIwNS_11char_traitsIwEEE5writeEPKwl`
- `__ZNSt3__113random_deviceC1ERKNS_12basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEEE`
- `__ZNSt3__113random_deviceD1Ev`
- `__ZNSt3__113random_deviceclEv`
- `__ZNSt3__114basic_iostreamIcNS_11char_traitsIcEEED0Ev`
- `__ZNSt3__114basic_iostreamIcNS_11char_traitsIcEEED1Ev`
- `__ZNSt3__114basic_iostreamIcNS_11char_traitsIcEEED2Ev`
- `__ZNSt3__115__thread_structC1Ev`
- `__ZNSt3__115__thread_structD1Ev`
- `__ZNSt3__115basic_streambufIcNS_11char_traitsIcEEE4syncEv`
- `__ZNSt3__115basic_streambufIcNS_11char_traitsIcEEE5imbueERKNS_6localeE`
- `__ZNSt3__115basic_streambufIcNS_11char_traitsIcEEE5uflowEv`
- `__ZNSt3__115basic_streambufIcNS_11char_traitsIcEEE6setbufEPcl`
- `__ZNSt3__115basic_streambufIcNS_11char_traitsIcEEE6xsgetnEPcl`
- `__ZNSt3__115basic_streambufIcNS_11char_traitsIcEEE6xsputnEPKcl`
- `__ZNSt3__115basic_streambufIcNS_11char_traitsIcEEE9showmanycEv`
- `__ZNSt3__118condition_variable10notify_allEv`
- `__ZNSt3__118condition_variable10notify_oneEv`
- `__ZNSt3__118condition_variable4waitERNS_11unique_lockINS_5mutexEEE`
- `__ZNSt3__118condition_variableD1Ev`
- `__ZNSt3__119__thread_local_dataEv`
- `__ZNSt3__120__throw_system_errorEiPKc`
- `__ZNSt3__14coutE`
- `__ZNSt3__15ctypeIcE2idE`
- `__ZNSt3__15mutex4lockEv`
- `__ZNSt3__15mutex6unlockEv`
- `__ZNSt3__15mutexD1Ev`
- `__ZNSt3__16__sortIRNS_6__lessIddEEPdEEvT0_S5_T_`
- `__ZNSt3__16__sortIRNS_6__lessIiiEEPiEEvT0_S5_T_`
- `__ZNSt3__16chrono12steady_clock3nowEv`
- `__ZNSt3__16chrono12system_clock3nowEv`
- `__ZNSt3__16localeC1ERKS0_`
- `__ZNSt3__16localeC1Ev`
- `__ZNSt3__16localeD1Ev`
- `__ZNSt3__16stoullERKNS_12basic_stringIcNS_11char_traitsIcEENS_9allocatorIcEEEEPmi`
- `__ZNSt3__16thread4joinEv`
- `__ZNSt3__16thread6detachEv`
- `__ZNSt3__16threadD1Ev`
- `__ZNSt3__17codecvtIcc11__mbstate_tE2idE`
- `__ZNSt3__18ios_base33__set_badbit_and_consider_rethrowEv`
- `__ZNSt3__18ios_base4initEPv`
- `__ZNSt3__18ios_base5clearEj`
- `__ZNSt3__19basic_iosIcNS_11char_traitsIcEEED2Ev`
- `__ZNSt3__19to_stringEi`
- `__ZNSt3__1plIcNS_11char_traitsIcEENS_9allocatorIcEEEENS_12basic_stringIT_T0_T1_EEPKS6_RKS9_`
- `__ZNSt8bad_castC1Ev`
- `__ZNSt8bad_castD1Ev`
- `__ZNSt9exceptionD2Ev`
- `__ZSt7nothrow`
- `__ZSt9terminatev`
- `__ZTINSt3__113basic_istreamIcNS_11char_traitsIcEEEE`
- `__ZTINSt3__113basic_ostreamIcNS_11char_traitsIcEEEE`
- `__ZTINSt3__114basic_iostreamIcNS_11char_traitsIcEEEE`
- `__ZTINSt3__115basic_streambufIcNS_11char_traitsIcEEEE`
- `__ZTISt12length_error`
- `__ZTISt12out_of_range`
- `__ZTISt20bad_array_new_length`
- `__ZTISt8bad_cast`
- `__ZTISt9exception`
- `__ZTVN10__cxxabiv117__class_type_infoE`
- `__ZTVN10__cxxabiv120__si_class_type_infoE`
- `__ZTVN10__cxxabiv121__vmi_class_type_infoE`
- `__ZTVNSt3__115basic_streambufIcNS_11char_traitsIcEEEE`
- `__ZTVSt12length_error`
- `__ZTVSt12out_of_range`
- `__ZThn16_NSt3__114basic_iostreamIcNS_11char_traitsIcEEED0Ev`
- `__ZThn16_NSt3__114basic_iostreamIcNS_11char_traitsIcEEED1Ev`
- `__ZTv0_n24_NSt3__113basic_istreamIcNS_11char_traitsIcEEED0Ev`
- `__ZTv0_n24_NSt3__113basic_istreamIcNS_11char_traitsIcEEED1Ev`
- `__ZTv0_n24_NSt3__113basic_ostreamIcNS_11char_traitsIcEEED0Ev`
- `__ZTv0_n24_NSt3__113basic_ostreamIcNS_11char_traitsIcEEED1Ev`
- `__ZTv0_n24_NSt3__114basic_iostreamIcNS_11char_traitsIcEEED0Ev`
- `__ZTv0_n24_NSt3__114basic_iostreamIcNS_11char_traitsIcEEED1Ev`
- `__ZdaPv`
- `__ZdaPvRKSt9nothrow_t`
- `__ZdlPv`
- `__ZdlPvRKSt9nothrow_t`
- `__Znam`
- `__ZnamRKSt9nothrow_t`
- `__Znwm`
- `__ZnwmRKSt9nothrow_t`
- `___cxa_allocate_exception`
- `___cxa_begin_catch`
- `___cxa_end_catch`
- `___cxa_free_exception`
- `___cxa_guard_abort`
- `___cxa_guard_acquire`
- `___cxa_guard_release`
- `___cxa_pure_virtual`
- `___cxa_rethrow`
- `___cxa_throw`
- `___dynamic_cast`
- `___gxx_personality_v0`

## libcurl (8)

- `_curl_easy_cleanup`
- `_curl_easy_getinfo`
- `_curl_easy_init`
- `_curl_easy_perform`
- `_curl_easy_reset`
- `_curl_easy_setopt`
- `_curl_global_cleanup`
- `_curl_global_init`

## libfmod (66)

- `_FMOD_Channel_GetDSPClock`
- `_FMOD_Channel_GetDelay`
- `_FMOD_Channel_GetFadePoints`
- `_FMOD_Channel_RemoveFadePoints`
- `_FMOD_Debug_Initialize`
- `_FMOD_Memory_GetStats`
- `_FMOD_System_Create`
- `_FMOD_System_LockDSP`
- `_FMOD_System_UnlockDSP`
- `__ZN4FMOD12ChannelGroup10getChannelEiPPNS_7ChannelE`
- `__ZN4FMOD12ChannelGroup14getNumChannelsEPi`
- `__ZN4FMOD12ChannelGroup7releaseEv`
- `__ZN4FMOD12ChannelGroup8addGroupEPS0_bPPNS_13DSPConnectionE`
- `__ZN4FMOD14ChannelControl10getNumDSPsEPi`
- `__ZN4FMOD14ChannelControl11getDSPClockEPyS1_`
- `__ZN4FMOD14ChannelControl11getUserDataEPPv`
- `__ZN4FMOD14ChannelControl11setCallbackEPF11FMOD_RESULTP19FMOD_CHANNELCONTROL24FMOD_CHANNELCONTROL_TYPE33FMOD_CHANNELCONTROL_CALLBACK_TYPEPvS6_E`
- `__ZN4FMOD14ChannelControl11setUserDataEPv`
- `__ZN4FMOD14ChannelControl12addFadePointEyf`
- `__ZN4FMOD14ChannelControl13setVolumeRampEb`
- `__ZN4FMOD14ChannelControl4stopEv`
- `__ZN4FMOD14ChannelControl6addDSPEiPNS_3DSPE`
- `__ZN4FMOD14ChannelControl6getDSPEiPPNS_3DSPE`
- `__ZN4FMOD14ChannelControl8getPitchEPf`
- `__ZN4FMOD14ChannelControl8setDelayEyyb`
- `__ZN4FMOD14ChannelControl8setPitchEf`
- `__ZN4FMOD14ChannelControl9getPausedEPb`
- `__ZN4FMOD14ChannelControl9getVolumeEPf`
- `__ZN4FMOD14ChannelControl9removeDSPEPNS_3DSPE`
- `__ZN4FMOD14ChannelControl9setPausedEb`
- `__ZN4FMOD14ChannelControl9setVolumeEf`
- `__ZN4FMOD3DSP15getMeteringInfoEP22FMOD_DSP_METERING_INFOS2_`
- `__ZN4FMOD3DSP16setParameterBoolEib`
- `__ZN4FMOD3DSP17setParameterFloatEif`
- `__ZN4FMOD3DSP18setMeteringEnabledEbb`
- `__ZN4FMOD3DSP7releaseEv`
- `__ZN4FMOD5Sound12getOpenStateEP14FMOD_OPENSTATEPjPbS4_`
- `__ZN4FMOD5Sound12setLoopCountEi`
- `__ZN4FMOD5Sound7releaseEv`
- `__ZN4FMOD5Sound9getLengthEPjj`
- `__ZN4FMOD6System10getVersionEPj`
- `__ZN4FMOD6System11createSoundEPKcjP22FMOD_CREATESOUNDEXINFOPPNS_5SoundE`
- `__ZN4FMOD6System11getCPUUsageEP14FMOD_CPU_USAGE`
- `__ZN4FMOD6System11mixerResumeEv`
- `__ZN4FMOD6System12createStreamEPKcjP22FMOD_CREATESOUNDEXINFOPPNS_5SoundE`
- `__ZN4FMOD6System12mixerSuspendEv`
- `__ZN4FMOD6System15createDSPByTypeE13FMOD_DSP_TYPEPPNS_3DSPE`
- `__ZN4FMOD6System16getDSPBufferSizeEPjPi`
- `__ZN4FMOD6System16setDSPBufferSizeEji`
- `__ZN4FMOD6System17getSoftwareFormatEPiP16FMOD_SPEAKERMODES1_`
- `__ZN4FMOD6System17setSoftwareFormatEi16FMOD_SPEAKERMODEi`
- `__ZN4FMOD6System18createChannelGroupEPKcPPNS_12ChannelGroupE`
- `__ZN4FMOD6System19getStreamBufferSizeEPjS1_`
- `__ZN4FMOD6System4initEijPv`
- `__ZN4FMOD6System5closeEv`
- `__ZN4FMOD6System6updateEv`
- `__ZN4FMOD6System7lockDSPEv`
- `__ZN4FMOD6System7releaseEv`
- `__ZN4FMOD6System9playSoundEPNS_5SoundEPNS_12ChannelGroupEbPPNS_7ChannelE`
- `__ZN4FMOD6System9unlockDSPEv`
- `__ZN4FMOD7Channel11getPositionEPjj`
- `__ZN4FMOD7Channel11setPositionEjj`
- `__ZN4FMOD7Channel12setLoopCountEi`
- `__ZN4FMOD7Channel13getLoopPointsEPjjS1_j`
- `__ZN4FMOD7Channel13setLoopPointsEjjjj`
- `__ZN4FMOD7Channel15getCurrentSoundEPPNS_5SoundE`

## libobjc (17)

- `_OBJC_CLASS_$_NSObject`
- `_OBJC_METACLASS_$_NSObject`
- `__objc_empty_cache`
- `_objc_alloc`
- `_objc_alloc_init`
- `_objc_autorelease`
- `_objc_enumerationMutation`
- `_objc_msgSend`
- `_objc_msgSendSuper2`
- `_objc_opt_class`
- `_objc_opt_isKindOfClass`
- `_objc_opt_respondsToSelector`
- `_objc_release`
- `_objc_retain`
- `_objc_setProperty_nonatomic`
- `_objc_sync_enter`
- `_objc_sync_exit`

## libsqlite3 (8)

- `_sqlite3_bind_text`
- `_sqlite3_close`
- `_sqlite3_column_text`
- `_sqlite3_finalize`
- `_sqlite3_open`
- `_sqlite3_prepare_v2`
- `_sqlite3_reset`
- `_sqlite3_step`

## libsteam_api (8)

- `_SteamAPI_GetHSteamUser`
- `_SteamAPI_RegisterCallback`
- `_SteamAPI_RunCallbacks`
- `_SteamAPI_Shutdown`
- `_SteamAPI_UnregisterCallback`
- `_SteamInternal_ContextInit`
- `_SteamInternal_FindOrCreateUserInterface`
- `_SteamInternal_SteamAPI_Init`

## libz (11)

- `_crc32`
- `_deflate`
- `_deflateEnd`
- `_deflateInit2_`
- `_gzclose`
- `_gzopen`
- `_gzread`
- `_inflate`
- `_inflateEnd`
- `_inflateInit2_`
- `_uncompress`
