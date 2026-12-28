/*
 * Linked into the Linux release daemon only (see .github/workflows/release.yml).
 *
 * The prebuilt ONNX Runtime library was compiled against glibc 2.38 headers, so it asks for the
 * C23 `__isoc23_strto*` functions. The release is linked on glibc 2.34, which does not have them;
 * they differ from the classic functions only in accepting a `0b` binary prefix.
 */
#define _GNU_SOURCE
#include <locale.h>
#include <stdlib.h>

long __isoc23_strtol(const char *s, char **end, int base) { return strtol(s, end, base); }
long long __isoc23_strtoll(const char *s, char **end, int base) { return strtoll(s, end, base); }
unsigned long __isoc23_strtoul(const char *s, char **end, int base) { return strtoul(s, end, base); }
unsigned long long __isoc23_strtoull(const char *s, char **end, int base) {
  return strtoull(s, end, base);
}
long long __isoc23_strtoll_l(const char *s, char **end, int base, locale_t locale) {
  return strtoll_l(s, end, base, locale);
}
unsigned long long __isoc23_strtoull_l(const char *s, char **end, int base, locale_t locale) {
  return strtoull_l(s, end, base, locale);
}
