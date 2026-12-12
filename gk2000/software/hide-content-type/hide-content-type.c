// LD_PRELOAD library for gamescope: hides the DRM connector property "content type".
//
// gamescope always sets it to "Game" (HDMI ALLM hint for TVs). On i915 that changes the AVI
// infoframe, which forces a full modeset, and the GameKid's HDMI-to-LCD board then blanks for
// ~2.5 s and flashes its blue "no signal" screen. The board ignores the hint, so hiding the
// property from gamescope keeps the mode set at boot and avoids that second blackout.
//
// gamescope finds properties by name through drmModeGetProperty, so renaming the property in
// the returned copy is enough. If gamescope ever looks it up another way, this does nothing.
//
// Build: gcc -shared -fPIC -O2 -Wall -o hide-content-type.so hide-content-type.c $(pkg-config --cflags libdrm)

#define _GNU_SOURCE
#include <dlfcn.h>
#include <string.h>
#include <xf86drmMode.h>

static const char HIDDEN_NAME[] = "content type";
static const char RENAMED[] = "content type (hidden)";
_Static_assert(sizeof(RENAMED) <= DRM_PROP_NAME_LEN, "renamed property name must fit drmModePropertyRes.name");

drmModePropertyPtr drmModeGetProperty(int fd, uint32_t property_id) {
    static drmModePropertyPtr (*real_get_property)(int, uint32_t);
    if (!real_get_property)
        real_get_property = (drmModePropertyPtr (*)(int, uint32_t))dlsym(RTLD_NEXT, "drmModeGetProperty");
    drmModePropertyPtr property = real_get_property(fd, property_id);
    if (property && strcmp(property->name, HIDDEN_NAME) == 0)
        memcpy(property->name, RENAMED, sizeof(RENAMED));
    return property;
}
