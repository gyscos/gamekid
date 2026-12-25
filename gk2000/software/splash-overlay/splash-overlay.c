// splash-overlay [--fade-in] IMAGE.ppm
//
// Shows a binary PPM (P6, maxval 255) at the top-left of the screen as a gamescope external
// overlay, drawn 1:1 on top of every other window: at once, or with --fade-in fading in over
// FADE_MS once it is drawn. On SIGTERM it fades out over FADE_MS (from where a fade-in got to),
// uncovering the windows below, then exits. Both fades go through the window's
// _NET_WM_WINDOW_OPACITY, which gamescope applies to the overlay.
//
// Gamescope only treats a window as an external overlay if GAMESCOPE_EXTERNAL_OVERLAY is set
// before the window is mapped (a property set afterwards is ignored), which is why this is not
// done with a stock image viewer and xprop.
//
// Build: cc -O2 -Wall -o splash-overlay splash-overlay.c -lX11

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define FADE_MS 500
#define FADE_STEP_MS 16 // about one 60 Hz frame
#define EVENT_POLL_MS 50
// A fade-in starts at this opacity, not 0: gamescope doesn't repaint for the content of a fully
// transparent external overlay, and the image then never shows.
#define FADE_IN_START 0.004 // ~1/255
// The splash's full opacity: just under 0xffffffff, and displayed the same. gamescope (3.17.3) draws the
// most opaque external overlay first and the others over it, so the splash covers gamekid-lockscreen (while
// gamescope composites by itself: see gamekid-pad).
#define OPACITY_MAX 0xfffffffeu

static volatile sig_atomic_t is_fade_requested = 0;

static void request_fade(int signal_number) {
    (void)signal_number;
    is_fade_requested = 1;
}

struct Image {
    int width;
    int height;
    unsigned char *rgb; // width * height * 3 bytes
};

static int read_ppm(const char *path, struct Image *image) {
    FILE *file = fopen(path, "rb");
    if (!file) {
        perror(path);
        return -1;
    }
    int maxval = 0;
    if (fscanf(file, "P6 %d %d %d", &image->width, &image->height, &maxval) != 3 || maxval != 255 ||
        fgetc(file) == EOF) {
        fprintf(stderr, "%s: not a binary PPM with maxval 255\n", path);
        fclose(file);
        return -1;
    }
    size_t size = (size_t)image->width * image->height * 3;
    image->rgb = malloc(size);
    if (!image->rgb || fread(image->rgb, 1, size, file) != size) {
        fprintf(stderr, "%s: truncated image data\n", path);
        fclose(file);
        return -1;
    }
    fclose(file);
    return 0;
}

struct Overlay {
    Display *display;
    Window window;
    GC gc;
    XImage *ximage;
    Atom opacity_atom;
    int is_drawn; // the image has been drawn at least once
};

// Draws the image on each Expose that has arrived.
static void handle_events(struct Overlay *overlay) {
    while (XPending(overlay->display)) {
        XEvent event;
        XNextEvent(overlay->display, &event);
        if (event.type == Expose && event.xexpose.count == 0) {
            XPutImage(overlay->display, overlay->window, overlay->gc, overlay->ximage, 0, 0, 0, 0,
                      overlay->ximage->width, overlay->ximage->height);
            XFlush(overlay->display);
            overlay->is_drawn = 1;
        }
    }
}

// Sets the window's opacity, from 0 (transparent) to 1 (OPACITY_MAX).
static void set_opacity(const struct Overlay *overlay, double level) {
    // _NET_WM_WINDOW_OPACITY: 0 is transparent, 0xffffffff opaque.
    long opacity = (long)(level * OPACITY_MAX);
    XChangeProperty(overlay->display, overlay->window, overlay->opacity_atom, XA_CARDINAL, 32,
                    PropModeReplace, (unsigned char *)&opacity, 1);
    XFlush(overlay->display);
}

// Fades from opacity `from` to `to` (smoothstep), in FADE_MS for a full fade. A fade-in
// (to > from) stops early when a fade-out is requested. Returns the opacity reached.
static double fade(struct Overlay *overlay, double from, double to) {
    const struct timespec step = {.tv_sec = 0, .tv_nsec = FADE_STEP_MS * 1000000L};
    int duration_ms = (int)(FADE_MS * (to > from ? to - from : from - to));
    double level = from;
    for (int elapsed_ms = 0; elapsed_ms <= duration_ms; elapsed_ms += FADE_STEP_MS) {
        if (to > from && is_fade_requested)
            break;
        double progress = duration_ms > 0 ? (double)elapsed_ms / duration_ms : 1;
        double eased = progress * progress * (3 - 2 * progress);
        level = from + (to - from) * eased;
        set_opacity(overlay, level);
        handle_events(overlay);
        nanosleep(&step, NULL);
    }
    if (to > from && is_fade_requested)
        return level;
    set_opacity(overlay, to); // the steps stop short of FADE_MS
    return to;
}

// Converts the image to an XImage of the default 24-bit TrueColor visual (32 bits per pixel).
static XImage *to_ximage(Display *display, Visual *visual, const struct Image *image) {
    uint32_t *pixels = malloc((size_t)image->width * image->height * 4);
    if (!pixels)
        return NULL;
    for (size_t i = 0; i < (size_t)image->width * image->height; i++) {
        const unsigned char *p = image->rgb + i * 3;
        pixels[i] = (uint32_t)p[0] << 16 | (uint32_t)p[1] << 8 | p[2];
    }
    return XCreateImage(display, visual, 24, ZPixmap, 0, (char *)pixels, image->width, image->height,
                        32, 0);
}

int main(int argc, char **argv) {
    int is_fade_in = argc == 3 && strcmp(argv[1], "--fade-in") == 0;
    if (argc != 2 && !is_fade_in) {
        fprintf(stderr, "usage: %s [--fade-in] IMAGE.ppm\n", argv[0]);
        return 2;
    }
    struct Image image;
    if (read_ppm(argv[argc - 1], &image) != 0)
        return 1;

    Display *display = XOpenDisplay(NULL);
    if (!display) {
        fprintf(stderr, "cannot open display\n");
        return 1;
    }
    int screen = DefaultScreen(display);
    Visual *visual = DefaultVisual(display, screen);
    if (DefaultDepth(display, screen) != 24 || visual->class != TrueColor) {
        fprintf(stderr, "needs a 24-bit TrueColor default visual\n");
        return 1;
    }
    XImage *ximage = to_ximage(display, visual, &image);
    if (!ximage) {
        fprintf(stderr, "out of memory\n");
        return 1;
    }

    Window window = XCreateSimpleWindow(display, RootWindow(display, screen), 0, 0, image.width,
                                        image.height, 0, 0, BlackPixel(display, screen));
    XClassHint class_hint = {.res_name = "splash-overlay", .res_class = "splash-overlay"};
    XSetClassHint(display, window, &class_hint);
    XStoreName(display, window, "splash-overlay");
    // Xlib takes format-32 property data as an array of long.
    long is_overlay = 1;
    XChangeProperty(display, window, XInternAtom(display, "GAMESCOPE_EXTERNAL_OVERLAY", False),
                    XA_CARDINAL, 32, PropModeReplace, (unsigned char *)&is_overlay, 1);
    XSelectInput(display, window, ExposureMask);

    struct Overlay overlay = {
        .display = display,
        .window = window,
        .gc = XCreateGC(display, window, 0, NULL),
        .ximage = ximage,
        .opacity_atom = XInternAtom(display, "_NET_WM_WINDOW_OPACITY", False),
    };
    double level = is_fade_in ? FADE_IN_START : 1;
    set_opacity(&overlay, level);

    struct sigaction action = {.sa_handler = request_fade};
    sigemptyset(&action.sa_mask);
    sigaction(SIGTERM, &action, NULL);
    XMapWindow(display, window);
    XFlush(display);

    struct pollfd connection = {.fd = ConnectionNumber(display), .events = POLLIN};
    while (!is_fade_requested) {
        handle_events(&overlay);
        if (overlay.is_drawn && level < 1)
            level = fade(&overlay, level, 1);
        else
            poll(&connection, 1, EVENT_POLL_MS);
    }
    fade(&overlay, level, 0);
    return 0;
}
