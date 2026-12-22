#include <stdio.h>
#include "embed.h"

int main(void) {
    embed_Mod mods[] = {{50.0, 1, 0}, {9.0, 2, 0}, {20.0, 1, 0}};
    uint64_t starts[] = {0, 2}, bad[] = {9};
    double out[2];
    embed_totals(mods, 3, starts, 2, out, 2);
    if (blood_cdylib_last_trap()) return 1;               /* after every call, on the same thread */
    printf("%g %g\n", out[0], out[1]);
    embed_totals(mods, 3, bad, 1, out, 2);                /* a range outside the list */
    if (blood_cdylib_last_trap()) printf("trapped: %s\n", blood_last_trap_msg());
    return 0;
}
