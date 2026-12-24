// gamekid-lockscreen FONT.ttf CLOCK_FONT.ttf
//
// The GameKid lock screen and play-time warnings, drawn as a gamescope external overlay (on top
// of every window, including a fullscreen game). It draws nothing by itself: the time keeper
// drives it with one command per line on stdin.
//
//   shot PATH.png       screenshot of the frozen game (same size as the screen)
//   title TEXT          why it locked ("Time's up!")
//   name TEXT           who was playing
//   colour R G B        their colour (0..255)
//   line N TEXT         info line N (0..3), empty TEXT clears it
//   action LABEL KEY    sets KEY's bottom-right action: LABEL, then KEY in a ring ("action CLOSE A");
//                       a new KEY adds an action (at most 2, side by side, the latest on the right),
//                       a known KEY replaces its label; no argument hides every action
//                       KEY "PLAY" draws a play symbol (a triangle) in the ring: the font has none
//   hold MS [KEY]       KEY is held: its ring fills over MS ms (0: released, empties it); without
//                       KEY, the first action's
//   lock                animate in: the screenshot shrinks into a card over its own blurred copy,
//                       with the lock sound
//   lock splash         the same, behind the boot splash (the screenshot is the splash image): the
//                       screenshot stays full screen while gamekid-splash-cover's splash overlay
//                       is up (waiting SPLASH_APPEAR_MS for it to appear), then shrinks; its unlock
//                       grows the card back to full screen, then fades the splash out (as the
//                       splash fades to ES-DE) over SPLASH_FADE_MS; when the splash overlay goes,
//                       it plays the boot sound and starts the shrink on the sound's hit,
//                       BOOT_SOUND_HIT_MS later
//   swap                the text panel (title, name, colour, lines) cross-fades to the one set by the
//                       commands that follow: the old one slides up and fades out, then the new one
//                       fades in (a new player taking over)
//   card hide           fade the card out (the game it showed was closed)
//   backdrop PATH.png   crossfade the blurred background to this image's (after "card hide": the
//                       screenshot no longer shows what is behind); the next lock drops it
//   unlock              animate out: the card grows back to full screen, then the overlay clears;
//                       without a card, the whole overlay fades out; with the unlock sound, unless
//                       "play unlock" came since the lock
//   play NAME           play sound NAME (boot, lock or unlock) now
//   badge TEXT          small time badge in the top right corner while playing (empty hides it)
//   countdown N         big countdown number while playing (0 hides it)
//   dump PATH.bmp       save the next drawn frame (for checking the look without a screen)
//   sound NAME PATH     play PATH as sound NAME (boot, lock or unlock) in place of SOUND_DIR/NAME.wav
//   boot-hit MS         the boot sound's hit, in place of BOOT_SOUND_HIT_MS (these two commands are for
//                       comparing sounds without a reboot)
//
// Each sound plays if its file exists: SOUND_DIR/boot.wav, lock.wav and unlock.wav.
//   quit
//
// It says "locked" on stdout each time a lock animation has ended.
//
// While locked, the time (24 h) shows in the top left corner in CLOCK_FONT, where ES-DE shows it over
// its game list. FONT replaces a CLOCK_FONT that doesn't open.
//
// The lock animation starts from the exact frame that the frozen game shows, so the overlay
// appears without a visible change; the unlock animation ends on it, so the overlay can vanish
// in one frame just before the game thaws. The window is transparent (per-pixel alpha) and
// unmapped while there is nothing to draw. Gamescope can keep an unmapped overlay's last frame on
// the screen (3.17.3 does), so the window presents CLEAR_FRAMES transparent frames before it is unmapped.
//
// Gamescope only treats a window as an external overlay if GAMESCOPE_EXTERNAL_OVERLAY is set
// before the window is mapped, so the window is created hidden and shown after the property.
//
// Build: cc -O2 -Wall -Wextra -o gamekid-lockscreen lockscreen.c $(pkg-config --cflags --libs sdl3 sdl3-ttf x11) -lm

#include <SDL3/SDL.h>
#include <SDL3_ttf/SDL_ttf.h>
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <errno.h>
#include <math.h>
#include <poll.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#define LOCK_MS 700
#define UNLOCK_MS 500
#define CARD_FADE_MS 300
#define INFO_LINES 4
#define TEXT_MAX 256
#define COMMAND_MAX 1024
#define CARD_MAX_W 0.52f  // of the screen
#define CARD_MAX_H 0.62f
#define BLACK_MAX 24       // brightest channel value that still counts as a black border
#define CARD_TILT_DEG -2.5f
#define CARD_BORDER_PX 6.0f
#define CARD_MARGIN_PX 44.0f
#define BLUR_STEPS 3     // successive halvings: 1024 -> 128 wide
#define DIM_ALPHA 0.55f  // black over the blurred background
#define PANEL_GAP_PX 36.0f
#define SWAP_MS 700  // the old text panel fades out over the first half, the new one in over the second
#define SWAP_SLIDE_PX 40.0f
#define CLEAR_FRAMES 3  // transparent frames before unmapping, so that gamescope latches one
#define COUNTDOWN_PULSE_MS 400
#define COUNTDOWN_RADIUS_PX 64.0f
#define RING_SEGMENTS 72          // per full turn
#define KEY_RADIUS_PX 24.0f       // the action key's ring
#define KEY_RING_PX 5.0f
#define PLAY_KEY "PLAY"           // drawn as a triangle
#define PLAY_SIZE_PX 9.0f         // from the triangle's centre to its corners
#define KEY_PAD_PX 14.0f          // around a key too wide for its ring, which becomes a pill
#define ACTION_MARGIN_PX 40.0f
#define ACTION_GAP_PX 48.0f       // between two actions
#define ACTIONS_MAX 2
#define CLOCK_SIZE_PX 17.5f       // the ES-DE theme's clock, at 1024 x 600
#define CLOCK_X_PX 28.0f
#define CLOCK_Y_PX 26.0f
#define SPLASH_CLASS "splash-overlay"  // splash-overlay's window class
#define SPLASH_APPEAR_MS 3000          // "lock splash" without a splash overlay: shrinks after this
#define SPLASH_POLL_MS 100
#define SPLASH_FADE_MS 500             // splash-overlay's FADE_MS
#define SOUND_DIR "/usr/local/share/gamekid"
#define SOUND_PLAYER "pw-play"
#define BOOT_SOUND_HIT_MS 480  // where the boot sound's rise lands on its bell: the shrink starts there

extern char **environ;

// PHASE_COVERED: "lock splash", full screen until the splash overlay above is gone.
typedef enum { PHASE_HIDDEN, PHASE_COVERED, PHASE_LOCKING, PHASE_LOCKED, PHASE_UNLOCKING } Phase;

typedef enum { SOUND_BOOT, SOUND_LOCK, SOUND_UNLOCK, SOUND_COUNT } Sound;
static const char *const SOUND_NAMES[SOUND_COUNT] = {"boot", "lock", "unlock"};

typedef struct {
    char text[TEXT_MAX];
    SDL_Texture *texture;  // rendered lazily, freed when the text or colour changes
} Label;

// A bottom-right action: a label, then a key that is held to do it.
typedef struct {
    Label label, key;
    Uint64 hold_start_ms, hold_ms;  // hold_ms 0: the key isn't held
} Action;

typedef struct {
    SDL_Window *window;
    SDL_Renderer *renderer;
    TTF_Font *font_big, *font_mid, *font_small, *font_huge, *font_clock;
    float w, h;
    SDL_Texture *shot, *blurred, *white;
    SDL_FRect content;  // the screenshot without its black borders (pillarbox of a 4:3 game)
    Label title, name, badge, countdown, clock;
    Action actions[ACTIONS_MAX];
    int action_count;
    Label lines[INFO_LINES];
    SDL_Color colour;
    // The text panel that a "swap" fades out, while the current one fades in.
    Label old_title, old_name, old_lines[INFO_LINES];
    SDL_Color old_colour;
    bool is_swapping;
    Uint64 swap_start_ms;
    Phase phase;
    Uint64 phase_start_ms, countdown_start_ms;
    bool is_mapped;
    int clear_frames;  // transparent frames presented since there was last something to draw
    bool is_card_hidden;
    bool is_splash_lock;  // the last lock was "lock splash"
    bool has_seen_splash;  // during PHASE_COVERED: the splash overlay has been up
    bool has_played_unlock;  // "play unlock" came since the last lock: "unlock" plays no sound
    Uint64 splash_polled_ms;
    Uint64 shrink_at_ms;  // during PHASE_COVERED: when the boot sound's hit is due; 0: not playing
    float unlock_from;  // the lock's progress when the unlock started (0..1)
    Display *splash_display;  // a connection of our own for finding the splash overlay; NULL: none
    SDL_Texture *backdrop;  // blurred, over the screenshot's blurred copy; NULL: none
    Uint64 backdrop_ms;
    SDL_Texture *frame;  // a fading frame is drawn here, then onto the window with its alpha
    Uint64 card_hidden_ms;
    char dump_path[TEXT_MAX];  // empty unless a dump was requested
    char sounds[SOUND_COUNT][TEXT_MAX];  // each sound's file
    Uint64 boot_sound_hit_ms;
} LockScreen;

static float ease_in_out(float t) {
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    return t < 0.5f ? 4 * t * t * t : 1 - powf(-2 * t + 2, 3) / 2;
}

static float lerp(float a, float b, float t) { return a + (b - a) * t; }

static void label_set(Label *label, const char *text) {
    if (strcmp(label->text, text) == 0) return;
    snprintf(label->text, sizeof label->text, "%s", text);
    SDL_DestroyTexture(label->texture);
    label->texture = NULL;
}

// Moves a label's text and texture into another, which it replaces; leaves the source empty.
static void label_move(Label *to, Label *from) {
    SDL_DestroyTexture(to->texture);
    *to = *from;
    from->text[0] = '\0';
    from->texture = NULL;
}

// The label's texture, rendered on first use; text longer than wrap_px wraps (0: never wraps).
static SDL_Texture *label_texture(LockScreen *s, Label *label, TTF_Font *font, SDL_Color colour, float wrap_px) {
    if (label->texture || label->text[0] == '\0') return label->texture;
    SDL_Surface *surface = TTF_RenderText_Blended_Wrapped(font, label->text, 0, colour, (int)wrap_px);
    if (!surface) {
        SDL_Log("text \"%s\": %s", label->text, SDL_GetError());
        return NULL;
    }
    label->texture = SDL_CreateTextureFromSurface(s->renderer, surface);
    SDL_DestroySurface(surface);
    return label->texture;
}

// Draws a label with its top-left corner at (x, y); returns its height.
static float draw_label(LockScreen *s, Label *label, TTF_Font *font, SDL_Color colour, float x, float y,
                        float wrap_px, float alpha) {
    SDL_Texture *texture = label_texture(s, label, font, colour, wrap_px);
    if (!texture) return 0;
    float tw, th;
    SDL_GetTextureSize(texture, &tw, &th);
    SDL_SetTextureAlphaModFloat(texture, alpha);
    SDL_FRect dst = {x, y, tw, th};
    SDL_RenderTexture(s->renderer, texture, NULL, &dst);
    return th;
}

// A blurred copy of the screenshot: halved BLUR_STEPS times with linear filtering, then drawn
// back up to full size with linear filtering.
static SDL_Texture *blur(LockScreen *s, SDL_Texture *source) {
    SDL_Texture *current = source;
    float w = s->w, h = s->h;
    for (int step = 0; step < BLUR_STEPS; step++) {
        w = SDL_ceilf(w / 2);
        h = SDL_ceilf(h / 2);
        SDL_Texture *smaller = SDL_CreateTexture(s->renderer, SDL_PIXELFORMAT_ARGB8888,
                                                 SDL_TEXTUREACCESS_TARGET, (int)w, (int)h);
        SDL_SetTextureScaleMode(smaller, SDL_SCALEMODE_LINEAR);
        SDL_SetRenderTarget(s->renderer, smaller);
        SDL_SetTextureBlendMode(current, SDL_BLENDMODE_NONE);
        SDL_RenderTexture(s->renderer, current, NULL, NULL);
        SDL_SetTextureBlendMode(current, SDL_BLENDMODE_BLEND);
        if (current != source) SDL_DestroyTexture(current);
        current = smaller;
    }
    SDL_SetRenderTarget(s->renderer, NULL);
    return current;
}

static bool is_black(const Uint32 *pixel) {
    Uint32 p = *pixel;
    return ((p >> 16) & 0xff) <= BLACK_MAX && ((p >> 8) & 0xff) <= BLACK_MAX && (p & 0xff) <= BLACK_MAX;
}

// The smallest rectangle that holds every non-black pixel; the whole image if it is all black.
static SDL_FRect content_rect(SDL_Surface *argb) {
    int x0 = argb->w, y0 = argb->h, x1 = -1, y1 = -1;
    for (int y = 0; y < argb->h; y++) {
        const Uint32 *row = (const Uint32 *)((const Uint8 *)argb->pixels + y * argb->pitch);
        for (int x = 0; x < argb->w; x++) {
            if (is_black(&row[x])) continue;
            if (x < x0) x0 = x;
            if (x > x1) x1 = x;
            if (y < y0) y0 = y;
            if (y > y1) y1 = y;
        }
    }
    if (x1 < 0) return (SDL_FRect){0, 0, (float)argb->w, (float)argb->h};
    return (SDL_FRect){(float)x0, (float)y0, (float)(x1 - x0 + 1), (float)(y1 - y0 + 1)};
}

// A PNG as an ARGB8888 surface; NULL (logged) if it can't be read.
static SDL_Surface *load_png(const char *path) {
    SDL_Surface *loaded = SDL_LoadPNG(path);
    SDL_Surface *surface = loaded ? SDL_ConvertSurface(loaded, SDL_PIXELFORMAT_ARGB8888) : NULL;
    SDL_DestroySurface(loaded);
    if (!surface) SDL_Log("%s: %s", path, SDL_GetError());
    return surface;
}

static void load_backdrop(LockScreen *s, const char *path) {
    SDL_Surface *surface = load_png(path);
    if (!surface) return;
    SDL_Texture *image = SDL_CreateTextureFromSurface(s->renderer, surface);
    SDL_DestroySurface(surface);
    SDL_SetTextureScaleMode(image, SDL_SCALEMODE_LINEAR);
    SDL_DestroyTexture(s->backdrop);
    s->backdrop = blur(s, image);
    SDL_DestroyTexture(image);
    s->backdrop_ms = SDL_GetTicks();
}

// The panel's labels render again (their wrap width follows the card, which follows the screenshot).
static void forget_panel_textures(LockScreen *s) {
    Label *labels[] = {&s->title, &s->name};
    for (size_t i = 0; i < SDL_arraysize(labels); i++) {
        SDL_DestroyTexture(labels[i]->texture);
        labels[i]->texture = NULL;
    }
    for (int i = 0; i < INFO_LINES; i++) {
        SDL_DestroyTexture(s->lines[i].texture);
        s->lines[i].texture = NULL;
    }
}

static void load_shot(LockScreen *s, const char *path) {
    SDL_Surface *surface = load_png(path);
    if (!surface) return;
    s->content = content_rect(surface);
    forget_panel_textures(s);
    SDL_DestroyTexture(s->shot);
    SDL_DestroyTexture(s->blurred);
    s->shot = SDL_CreateTextureFromSurface(s->renderer, surface);
    SDL_DestroySurface(surface);
    SDL_SetTextureScaleMode(s->shot, SDL_SCALEMODE_LINEAR);
    s->blurred = blur(s, s->shot);
}

static void set_overlay_property(SDL_Window *window) {
    SDL_PropertiesID props = SDL_GetWindowProperties(window);
    Display *display = SDL_GetPointerProperty(props, SDL_PROP_WINDOW_X11_DISPLAY_POINTER, NULL);
    Window xwindow = (Window)SDL_GetNumberProperty(props, SDL_PROP_WINDOW_X11_WINDOW_NUMBER, 0);
    if (!display || !xwindow) {
        SDL_Log("not an X11 window: gamescope can't show it as an overlay");
        return;
    }
    Atom overlay = XInternAtom(display, "GAMESCOPE_EXTERNAL_OVERLAY", False);
    unsigned long one = 1;
    XChangeProperty(display, xwindow, overlay, XA_CARDINAL, 32, PropModeReplace,
                    (unsigned char *)&one, 1);
    XFlush(display);
}

static void set_mapped(LockScreen *s, bool is_mapped) {
    if (s->is_mapped == is_mapped) return;
    s->is_mapped = is_mapped;
    if (is_mapped)
        SDL_ShowWindow(s->window);
    else
        SDL_HideWindow(s->window);
}


static void start_phase(LockScreen *s, Phase phase) {
    s->phase = phase;
    s->phase_start_ms = SDL_GetTicks();
}

// The action of KEY; NULL if there is none.
static Action *find_action(LockScreen *s, const char *key) {
    for (int i = 0; i < s->action_count; i++)
        if (strcmp(s->actions[i].key.text, key) == 0) return &s->actions[i];
    return NULL;
}

// "action": no argument hides every action; "LABEL KEY" sets KEY's.
static void set_action(LockScreen *s, char *argument) {
    char *key = strrchr(argument, ' ');
    if (!key) {
        for (int i = 0; i < s->action_count; i++) {
            label_set(&s->actions[i].label, "");
            label_set(&s->actions[i].key, "");
        }
        s->action_count = 0;
        return;
    }
    *key++ = '\0';
    Action *action = find_action(s, key);
    if (!action) {
        if (s->action_count == ACTIONS_MAX) {
            SDL_Log("too many actions, %s ignored", key);
            return;
        }
        action = &s->actions[s->action_count++];
        label_set(&action->key, key);
    }
    label_set(&action->label, argument);
    action->hold_ms = 0;
}

// "hold MS [KEY]".
static void set_hold(LockScreen *s, const char *argument) {
    char *rest;
    Uint64 ms = strtoull(argument, &rest, 10);
    while (*rest == ' ') rest++;
    Action *action = *rest ? find_action(s, rest) : (s->action_count > 0 ? &s->actions[0] : NULL);
    if (!action) {
        SDL_Log("hold: no action for key \"%s\"", rest);
        return;
    }
    action->hold_ms = ms;
    action->hold_start_ms = SDL_GetTicks();
}

static int ignore_x_error(Display *display, XErrorEvent *error) {
    (void)display;
    (void)error;
    return 0;
}

// Whether `window` or one of its descendants (depth levels down) is a viewable splash overlay.
static bool has_splash(Display *display, Window window, int depth) {
    XClassHint hint = {0};
    bool is_splash = false;
    if (XGetClassHint(display, window, &hint)) {
        is_splash = hint.res_class && strcmp(hint.res_class, SPLASH_CLASS) == 0;
        XFree(hint.res_name);
        XFree(hint.res_class);
    }
    XWindowAttributes attributes;
    if (is_splash) return XGetWindowAttributes(display, window, &attributes) && attributes.map_state == IsViewable;
    if (depth == 0) return false;
    Window root, parent, *children = NULL;
    unsigned int count = 0;
    if (!XQueryTree(display, window, &root, &parent, &children, &count)) return false;
    bool is_found = false;
    for (unsigned int i = 0; i < count && !is_found; i++) is_found = has_splash(display, children[i], depth - 1);
    XFree(children);
    return is_found;
}

// Whether gamekid-splash-cover's splash overlay is on screen. Windows can go while they are looked
// at: their errors are ignored, on this connection of our own.
static bool is_splash_up(LockScreen *s) {
    if (!s->splash_display) return false;
    int (*previous)(Display *, XErrorEvent *) = XSetErrorHandler(ignore_x_error);
    bool is_up = has_splash(s->splash_display, DefaultRootWindow(s->splash_display), 2);
    XSync(s->splash_display, False);
    XSetErrorHandler(previous);
    return is_up;
}

// Starts playing a sound, without waiting for it. Whether it started: not without its file, or
// when the player cannot start (logged).
static bool start_sound(LockScreen *s, Sound sound) {
    if (access(s->sounds[sound], R_OK) != 0) return false;
    char *argv[] = {SOUND_PLAYER, s->sounds[sound], NULL};
    pid_t pid;
    int error = posix_spawnp(&pid, SOUND_PLAYER, NULL, NULL, argv, environ);
    if (error) {
        SDL_Log("cannot start %s: %s", SOUND_PLAYER, strerror(error));
        return false;
    }
    return true;
}

// The sound called `name`; SOUND_COUNT if there is none.
static Sound sound_named(const char *name) {
    for (int i = 0; i < SOUND_COUNT; i++)
        if (strcmp(name, SOUND_NAMES[i]) == 0) return (Sound)i;
    return SOUND_COUNT;
}

// "sound NAME PATH".
static void set_sound(LockScreen *s, char *argument) {
    char *path = strchr(argument, ' ');
    if (path) *path++ = '\0';
    Sound sound = sound_named(argument);
    if (!path || sound == SOUND_COUNT) {
        SDL_Log("sound needs boot, lock or unlock, then a path: %s", argument);
        return;
    }
    snprintf(s->sounds[sound], sizeof s->sounds[sound], "%s", path);
}

// "play NAME".
static void play(LockScreen *s, const char *argument) {
    Sound sound = sound_named(argument);
    if (sound == SOUND_COUNT) {
        SDL_Log("play needs boot, lock or unlock: %s", argument);
        return;
    }
    start_sound(s, sound);
    if (sound == SOUND_UNLOCK) s->has_played_unlock = true;
}

// PHASE_COVERED: once the splash overlay is gone (or never came), starts the boot sound, then the
// lock animation on its hit.
static void follow_splash(LockScreen *s, Uint64 now) {
    if (s->shrink_at_ms) {
        if (now >= s->shrink_at_ms) start_phase(s, PHASE_LOCKING);
        return;
    }
    if (now - s->splash_polled_ms < SPLASH_POLL_MS) return;
    s->splash_polled_ms = now;
    if (is_splash_up(s)) {
        s->has_seen_splash = true;
        return;
    }
    if (!s->has_seen_splash && now - s->phase_start_ms < SPLASH_APPEAR_MS) return;
    if (start_sound(s, SOUND_BOOT))
        s->shrink_at_ms = now + s->boot_sound_hit_ms;
    else
        start_phase(s, PHASE_LOCKING);
}

static void handle_command(LockScreen *s, char *line) {
    char *argument = strchr(line, ' ');
    if (argument) *argument++ = '\0';
    else argument = "";
    if (strcmp(line, "shot") == 0) load_shot(s, argument);
    else if (strcmp(line, "swap") == 0) {
        label_move(&s->old_title, &s->title);
        label_move(&s->old_name, &s->name);
        for (int i = 0; i < INFO_LINES; i++) label_move(&s->old_lines[i], &s->lines[i]);
        s->old_colour = s->colour;
        s->is_swapping = true;
        s->swap_start_ms = SDL_GetTicks();
    }
    else if (strcmp(line, "title") == 0) label_set(&s->title, argument);
    else if (strcmp(line, "name") == 0) label_set(&s->name, argument);
    else if (strcmp(line, "action") == 0) set_action(s, argument);
    else if (strcmp(line, "badge") == 0) label_set(&s->badge, argument);
    else if (strcmp(line, "hold") == 0) set_hold(s, argument);
    else if (strcmp(line, "colour") == 0) {
        int r, g, b;
        if (sscanf(argument, "%d %d %d", &r, &g, &b) != 3) {
            SDL_Log("colour needs R G B: %s", argument);
            return;
        }
        s->colour = (SDL_Color){(Uint8)r, (Uint8)g, (Uint8)b, 255};
        SDL_DestroyTexture(s->name.texture);  // re-rendered in the new colour
        s->name.texture = NULL;
    } else if (strcmp(line, "line") == 0) {
        char *text = strchr(argument, ' ');
        int n = atoi(argument);
        if (n < 0 || n >= INFO_LINES) {
            SDL_Log("line number out of range: %d", n);
            return;
        }
        label_set(&s->lines[n], text ? text + 1 : "");
    } else if (strcmp(line, "countdown") == 0) {
        int n = atoi(argument);
        char text[16] = "";
        if (n > 0) snprintf(text, sizeof text, "%d", n);
        if (strcmp(text, s->countdown.text) != 0) s->countdown_start_ms = SDL_GetTicks();
        label_set(&s->countdown, text);
    } else if (strcmp(line, "lock") == 0) {
        if (!s->shot) {
            SDL_Log("lock without a screenshot");
            return;
        }
        s->is_splash_lock = strcmp(argument, "splash") == 0;
        if (!s->is_splash_lock && argument[0]) SDL_Log("lock takes nothing or \"splash\": %s", argument);
        s->is_card_hidden = false;
        SDL_DestroyTexture(s->backdrop);
        s->backdrop = NULL;
        s->has_seen_splash = false;
        s->splash_polled_ms = 0;
        s->shrink_at_ms = 0;
        s->has_played_unlock = false;
        start_phase(s, s->is_splash_lock ? PHASE_COVERED : PHASE_LOCKING);
        if (!s->is_splash_lock) start_sound(s, SOUND_LOCK);
    } else if (strcmp(line, "card") == 0) {
        if (strcmp(argument, "hide") != 0) {
            SDL_Log("card takes \"hide\": %s", argument);
            return;
        }
        s->is_card_hidden = true;
        s->card_hidden_ms = SDL_GetTicks();
    } else if (strcmp(line, "backdrop") == 0) {
        load_backdrop(s, argument);
    } else if (strcmp(line, "unlock") == 0) {
        if (s->phase == PHASE_COVERED || s->phase == PHASE_LOCKING || s->phase == PHASE_LOCKED) {
            float elapsed = (float)(SDL_GetTicks() - s->phase_start_ms);
            s->unlock_from = s->phase == PHASE_COVERED ? 0
                             : s->phase == PHASE_LOCKING ? ease_in_out(elapsed / LOCK_MS)
                                                         : 1;
            start_phase(s, PHASE_UNLOCKING);
            if (!s->has_played_unlock) start_sound(s, SOUND_UNLOCK);
        }
    } else if (strcmp(line, "play") == 0) {
        play(s, argument);
    } else if (strcmp(line, "sound") == 0) {
        set_sound(s, argument);
    } else if (strcmp(line, "boot-hit") == 0) {
        s->boot_sound_hit_ms = strtoull(argument, NULL, 10);
    } else if (strcmp(line, "dump") == 0) {
        snprintf(s->dump_path, sizeof s->dump_path, "%s", argument);
    } else if (strcmp(line, "quit") == 0) {
        SDL_Event quit = {.type = SDL_EVENT_QUIT};
        SDL_PushEvent(&quit);
    } else {
        SDL_Log("unknown command: %s", line);
    }
}

// Reads whatever stdin has without blocking and runs the complete lines; returns false at EOF.
static bool read_commands(LockScreen *s) {
    static char buffer[COMMAND_MAX];
    static size_t used = 0;
    struct pollfd input = {.fd = STDIN_FILENO, .events = POLLIN};
    while (poll(&input, 1, 0) > 0) {
        ssize_t n = read(STDIN_FILENO, buffer + used, sizeof buffer - 1 - used);
        if (n == 0) return false;
        if (n < 0) {
            if (errno == EINTR) continue;
            SDL_Log("stdin: %s", strerror(errno));
            return false;
        }
        used += (size_t)n;
        buffer[used] = '\0';
        char *start = buffer, *end;
        while ((end = strchr(start, '\n'))) {
            *end = '\0';
            handle_command(s, start);
            start = end + 1;
        }
        used -= (size_t)(start - buffer);
        memmove(buffer, start, used);
        if (used == sizeof buffer - 1) {
            SDL_Log("command line too long, dropped");
            used = 0;
        }
    }
    return true;
}

// A ring between radii r_in and r_out (r_in 0: a disc), from angle a0 to a1 (radians, 0 = up,
// clockwise).
static void draw_ring(LockScreen *s, float cx, float cy, float r_in, float r_out, float a0, float a1,
                      SDL_Color colour, float alpha) {
    int segments = (int)SDL_ceilf(RING_SEGMENTS * (a1 - a0) / (2 * SDL_PI_F));
    if (segments < 1) return;
    SDL_FColor c = {colour.r / 255.0f, colour.g / 255.0f, colour.b / 255.0f, colour.a / 255.0f * alpha};
    SDL_Vertex vertices[(RING_SEGMENTS + 1) * 2];
    int indices[RING_SEGMENTS * 6];
    for (int i = 0; i <= segments; i++) {
        float a = a0 + (a1 - a0) * i / segments, dx = SDL_sinf(a), dy = -SDL_cosf(a);
        vertices[2 * i] = (SDL_Vertex){{cx + dx * r_in, cy + dy * r_in}, c, {0, 0}};
        vertices[2 * i + 1] = (SDL_Vertex){{cx + dx * r_out, cy + dy * r_out}, c, {0, 0}};
    }
    for (int i = 0; i < segments; i++) {
        int q[6] = {2 * i, 2 * i + 1, 2 * i + 3, 2 * i, 2 * i + 3, 2 * i + 2};
        memcpy(&indices[6 * i], q, sizeof q);
    }
    SDL_RenderGeometry(s->renderer, NULL, vertices, 2 * (segments + 1), indices, 6 * segments);
}

// A rectangle with fully rounded ends.
static void draw_pill(LockScreen *s, SDL_FRect rect, SDL_Color colour, float alpha) {
    float r = rect.h / 2;
    SDL_FRect middle = {rect.x + r, rect.y, rect.w - 2 * r, rect.h};
    SDL_SetRenderDrawColorFloat(s->renderer, colour.r / 255.0f, colour.g / 255.0f, colour.b / 255.0f,
                                colour.a / 255.0f * alpha);
    SDL_RenderFillRect(s->renderer, &middle);
    draw_ring(s, rect.x + r, rect.y + r, 0, r, SDL_PI_F, 2 * SDL_PI_F, colour, alpha);
    draw_ring(s, rect.x + rect.w - r, rect.y + r, 0, r, 0, SDL_PI_F, colour, alpha);
}

// A pill's outline, `thickness` wide inside `rect`.
static void draw_pill_outline(LockScreen *s, SDL_FRect rect, float thickness, SDL_Color colour, float alpha) {
    float r = rect.h / 2;
    draw_ring(s, rect.x + r, rect.y + r, r - thickness, r, SDL_PI_F, 2 * SDL_PI_F, colour, alpha);
    draw_ring(s, rect.x + rect.w - r, rect.y + r, r - thickness, r, 0, SDL_PI_F, colour, alpha);
    SDL_SetRenderDrawColorFloat(s->renderer, colour.r / 255.0f, colour.g / 255.0f, colour.b / 255.0f,
                                colour.a / 255.0f * alpha);
    SDL_FRect edges[2] = {{rect.x + r, rect.y, rect.w - 2 * r, thickness},
                          {rect.x + r, rect.y + rect.h - thickness, rect.w - 2 * r, thickness}};
    SDL_RenderFillRects(s->renderer, edges, 2);
}

// A filled triangle pointing right, centred on (cx, cy): the play symbol.
static void draw_play_symbol(LockScreen *s, float cx, float cy, float alpha) {
    SDL_FColor c = {1, 1, 1, alpha};
    float r = PLAY_SIZE_PX;
    SDL_Vertex vertices[3] = {
        {{cx + r, cy}, c, {0, 0}},
        {{cx - r / 2, cy - r * 0.866f}, c, {0, 0}},
        {{cx - r / 2, cy + r * 0.866f}, c, {0, 0}},
    };
    SDL_RenderGeometry(s->renderer, NULL, vertices, 3, NULL, 0);
}

// An action with its key's right edge at `right`: its label, then its key in a ring that fills while
// it is held (a key too wide for the ring gets a pill that fills from the left). Returns the
// action's left edge.
static float draw_action(LockScreen *s, Action *action, float right, float alpha) {
    SDL_Color white = {255, 255, 255, 255}, dim = {255, 255, 255, 70};
    bool is_play = strcmp(action->key.text, PLAY_KEY) == 0;
    SDL_Texture *key = is_play ? NULL : label_texture(s, &action->key, s->font_mid, white, 0);
    if (!key && !is_play) return right;
    float tw = 0, th = 0;
    if (key) SDL_GetTextureSize(key, &tw, &th);
    float key_w = SDL_max(2 * KEY_RADIUS_PX, tw + 2 * KEY_PAD_PX);
    float cx = right - key_w / 2, cy = s->h - ACTION_MARGIN_PX - KEY_RADIUS_PX;
    float progress = 0;
    if (action->hold_ms > 0)
        progress = SDL_clamp((float)(SDL_GetTicks() - action->hold_start_ms) / action->hold_ms, 0, 1);
    if (key_w <= 2 * KEY_RADIUS_PX) {
        draw_ring(s, cx, cy, KEY_RADIUS_PX - KEY_RING_PX, KEY_RADIUS_PX, 0, 2 * SDL_PI_F, dim, alpha);
        draw_ring(s, cx, cy, 0, (KEY_RADIUS_PX - KEY_RING_PX) * progress, 0, 2 * SDL_PI_F, s->colour,
                  alpha * 0.6f);
        draw_ring(s, cx, cy, KEY_RADIUS_PX - KEY_RING_PX, KEY_RADIUS_PX, 0, 2 * SDL_PI_F * progress, s->colour,
                  alpha);
    } else {
        SDL_FRect pill = {right - key_w, cy - KEY_RADIUS_PX, key_w, 2 * KEY_RADIUS_PX};
        SDL_FRect inside = {pill.x + KEY_RING_PX, pill.y + KEY_RING_PX, pill.w - 2 * KEY_RING_PX,
                            pill.h - 2 * KEY_RING_PX};
        draw_pill_outline(s, pill, KEY_RING_PX, dim, alpha);
        if (progress > 0) {
            SDL_Rect filled = {(int)pill.x, (int)pill.y, (int)SDL_ceilf(pill.w * progress), (int)SDL_ceilf(pill.h)};
            SDL_SetRenderClipRect(s->renderer, &filled);
            draw_pill(s, inside, s->colour, alpha * 0.6f);
            draw_pill_outline(s, pill, KEY_RING_PX, s->colour, alpha);
            SDL_SetRenderClipRect(s->renderer, NULL);
        }
    }
    SDL_FRect dst;
    if (is_play) {
        draw_play_symbol(s, cx, cy, alpha);
    } else {
        SDL_SetTextureAlphaModFloat(key, alpha);
        dst = (SDL_FRect){cx - tw / 2, cy - th / 2, tw, th};
        SDL_RenderTexture(s->renderer, key, NULL, &dst);
    }
    float left = right - key_w;
    SDL_Texture *label = label_texture(s, &action->label, s->font_mid, white, 0);
    if (!label) return left;
    SDL_GetTextureSize(label, &tw, &th);
    SDL_SetTextureAlphaModFloat(label, alpha);
    dst = (SDL_FRect){left - 12 - tw, cy - th / 2, tw, th};
    SDL_RenderTexture(s->renderer, label, NULL, &dst);
    return dst.x;
}

// The actions at the bottom right, side by side, the latest on the right.
static void draw_actions(LockScreen *s, float alpha) {
    float right = s->w - ACTION_MARGIN_PX;
    for (int i = s->action_count - 1; i >= 0; i--)
        right = draw_action(s, &s->actions[i], right, alpha) - ACTION_GAP_PX;
}

static void draw_rotated_rect(LockScreen *s, SDL_FRect rect, float angle, SDL_Color colour, float alpha) {
    SDL_SetTextureColorMod(s->white, colour.r, colour.g, colour.b);
    SDL_SetTextureAlphaModFloat(s->white, alpha);
    SDL_RenderTextureRotated(s->renderer, s->white, NULL, &rect, angle, NULL, SDL_FLIP_NONE);
}

// Where the card settles: the screenshot's content, as large as fits on the left, centred vertically.
static SDL_FRect card_rect(const LockScreen *s) {
    float scale = SDL_min(s->w * CARD_MAX_W / s->content.w, s->h * CARD_MAX_H / s->content.h);
    float w = s->content.w * scale, h = s->content.h * scale;
    return (SDL_FRect){CARD_MARGIN_PX, (s->h - h) / 2, w, h};
}

// The text panel (title, name, info lines) with its top-left corner at (x, y), wrapped at wrap_px.
static void draw_panel(LockScreen *s, Label *title, Label *name, Label *lines, SDL_Color colour, float x, float y,
                       float wrap_px, float alpha) {
    SDL_Color white = {255, 255, 255, 255}, grey = {200, 200, 210, 255};
    bool has_name = name->text[0] != '\0';
    TTF_Font *title_font = has_name ? s->font_mid : s->font_big;
    y += draw_label(s, title, title_font, has_name ? grey : white, x, y, wrap_px, alpha) + 4;
    y += draw_label(s, name, s->font_big, colour, x, y, wrap_px, alpha) + 10;
    for (int i = 0; i < INFO_LINES; i++)
        y += draw_label(s, &lines[i], s->font_mid, white, x, y, wrap_px, alpha) + 6;
}


static void draw_clock(LockScreen *s, float alpha) {
    time_t now = time(NULL);
    struct tm local;
    char text[sizeof "HH:MM"];
    if (!localtime_r(&now, &local) || strftime(text, sizeof text, "%H:%M", &local) == 0) return;
    label_set(&s->clock, text);
    draw_label(s, &s->clock, s->font_clock, (SDL_Color){255, 255, 255, 255}, CLOCK_X_PX, CLOCK_Y_PX, 0, alpha);
}

// The lock screen at progress t (0 = the bare screenshot, 1 = card + panel).
static void draw_lock(LockScreen *s, float t) {
    SDL_Renderer *r = s->renderer;
    SDL_SetTextureAlphaModFloat(s->shot, 1);
    SDL_RenderTexture(r, s->shot, NULL, NULL);
    SDL_SetTextureAlphaModFloat(s->blurred, t);
    SDL_RenderTexture(r, s->blurred, NULL, NULL);
    if (s->backdrop) {
        float fade = SDL_clamp((float)(SDL_GetTicks() - s->backdrop_ms) / CARD_FADE_MS, 0, 1);
        SDL_SetTextureAlphaModFloat(s->backdrop, t * ease_in_out(fade));
        SDL_RenderTexture(r, s->backdrop, NULL, NULL);
    }
    SDL_SetRenderDrawColorFloat(r, 0, 0, 0, DIM_ALPHA * t);
    SDL_RenderFillRect(r, NULL);

    SDL_FRect from = s->content, to = card_rect(s);
    SDL_FRect card = {lerp(from.x, to.x, t), lerp(from.y, to.y, t), lerp(from.w, to.w, t), lerp(from.h, to.h, t)};
    float angle = CARD_TILT_DEG * t, border = CARD_BORDER_PX * t;
    SDL_FRect frame = {card.x - border, card.y - border, card.w + 2 * border, card.h + 2 * border};
    float card_alpha = 1;
    if (s->is_card_hidden)
        card_alpha = 1 - SDL_clamp((float)(SDL_GetTicks() - s->card_hidden_ms) / CARD_FADE_MS, 0, 1);
    if (card_alpha > 0) {
        draw_rotated_rect(s, frame, angle, (SDL_Color){255, 255, 255, 255}, t * card_alpha);
        SDL_SetTextureAlphaModFloat(s->shot, card_alpha);
        SDL_RenderTextureRotated(r, s->shot, &s->content, &card, angle, NULL, SDL_FLIP_NONE);
        SDL_SetTextureAlphaModFloat(s->shot, 1);
    }

    // Text panel: slides in from the right and fades in over the second half.
    float text_t = ease_in_out(SDL_clamp(t * 2 - 1, 0, 1));
    float x = to.x + to.w + PANEL_GAP_PX + (1 - text_t) * 80;
    float y = to.y - 6;
    float wrap_px = s->w - (to.x + to.w + PANEL_GAP_PX) - ACTION_MARGIN_PX;
    if (s->is_swapping) {
        float swap = SDL_clamp((float)(SDL_GetTicks() - s->swap_start_ms) / SWAP_MS, 0, 1);
        float out = ease_in_out(SDL_clamp(swap * 2, 0, 1)), in = ease_in_out(SDL_clamp(swap * 2 - 1, 0, 1));
        if (out < 1)
            draw_panel(s, &s->old_title, &s->old_name, s->old_lines, s->old_colour, x, y - out * SWAP_SLIDE_PX,
                       wrap_px, text_t * (1 - out));
        draw_panel(s, &s->title, &s->name, s->lines, s->colour, x + (1 - in) * SWAP_SLIDE_PX, y, wrap_px,
                   text_t * in);
        if (swap >= 1) s->is_swapping = false;
    } else {
        draw_panel(s, &s->title, &s->name, s->lines, s->colour, x, y, wrap_px, text_t);
    }

    draw_actions(s, text_t);
    draw_clock(s, text_t);
}

// The lock screen at progress t, faded to `alpha` as a whole. The fade is in the pixels' alpha:
// gamescope doesn't show _NET_WM_WINDOW_OPACITY on this (per-pixel alpha) overlay.
static void draw_faded_lock(LockScreen *s, float t, float alpha) {
    if (alpha >= 1) {
        draw_lock(s, t);
        return;
    }
    if (!s->frame) {
        s->frame = SDL_CreateTexture(s->renderer, SDL_PIXELFORMAT_ARGB8888, SDL_TEXTUREACCESS_TARGET, (int)s->w,
                                     (int)s->h);
        SDL_SetTextureBlendMode(s->frame, SDL_BLENDMODE_BLEND);
    }
    SDL_SetRenderTarget(s->renderer, s->frame);
    SDL_SetRenderDrawColor(s->renderer, 0, 0, 0, 0);
    SDL_RenderClear(s->renderer);
    draw_lock(s, t);
    SDL_SetRenderTarget(s->renderer, NULL);
    SDL_SetTextureAlphaModFloat(s->frame, alpha);
    SDL_RenderTexture(s->renderer, s->frame, NULL, NULL);
}

static void draw_warnings(LockScreen *s, Uint64 now) {
    SDL_Renderer *r = s->renderer;
    SDL_Texture *badge = label_texture(s, &s->badge, s->font_small, (SDL_Color){255, 255, 255, 255}, 0);
    if (badge) {
        float tw, th;
        SDL_GetTextureSize(badge, &tw, &th);
        SDL_FRect back = {s->w - tw - 48, 16, tw + 32, th + 10};
        draw_pill(s, back, s->colour, 0.85f);
        SDL_SetTextureAlphaModFloat(badge, 1);
        SDL_FRect dst = {back.x + 16, back.y + 5, tw, th};
        SDL_RenderTexture(r, badge, NULL, &dst);
    }
    SDL_Texture *number = label_texture(s, &s->countdown, s->font_huge, (SDL_Color){255, 255, 255, 255}, 0);
    if (number) {
        // Each new number pops in large and settles.
        float t = SDL_clamp((float)(now - s->countdown_start_ms) / COUNTDOWN_PULSE_MS, 0, 1);
        float scale = lerp(1.6f, 1.0f, ease_in_out(t)), tw, th;
        SDL_GetTextureSize(number, &tw, &th);
        float cx = s->w - ACTION_MARGIN_PX - COUNTDOWN_RADIUS_PX, cy = 150;
        draw_ring(s, cx, cy, 0, COUNTDOWN_RADIUS_PX, 0, 2 * SDL_PI_F, s->colour, 0.85f);
        SDL_FRect dst = {cx - tw * scale / 2, cy - th * scale / 2, tw * scale, th * scale};
        SDL_SetTextureAlphaModFloat(number, 1);
        SDL_RenderTexture(r, number, NULL, &dst);
    }
}

static void draw(LockScreen *s) {
    Uint64 now = SDL_GetTicks();
    if (s->phase == PHASE_COVERED) follow_splash(s, now);
    float elapsed = (float)(now - s->phase_start_ms);
    bool is_warning = s->badge.text[0] || s->countdown.text[0];
    if (s->phase == PHASE_LOCKING && elapsed >= LOCK_MS) {
        s->phase = PHASE_LOCKED;
        puts("locked");
        fflush(stdout);
    }
    float unlock_ms = s->is_splash_lock && !s->is_card_hidden ? UNLOCK_MS + SPLASH_FADE_MS : UNLOCK_MS;
    if (s->phase == PHASE_UNLOCKING && elapsed >= unlock_ms) s->phase = PHASE_HIDDEN;

    if (s->phase != PHASE_HIDDEN || is_warning) {
        s->clear_frames = 0;
        set_mapped(s, true);
    } else if (s->clear_frames >= CLEAR_FRAMES) {
        set_mapped(s, false);
    } else if (s->is_mapped) {
        s->clear_frames++;
    }
    if (!s->is_mapped) return;

    SDL_SetRenderDrawColor(s->renderer, 0, 0, 0, 0);
    SDL_RenderClear(s->renderer);
    switch (s->phase) {
        case PHASE_COVERED: draw_lock(s, 0); break;
        case PHASE_LOCKING: draw_lock(s, ease_in_out(elapsed / LOCK_MS)); break;
        case PHASE_LOCKED: draw_lock(s, 1); break;
        case PHASE_UNLOCKING:
            if (s->is_card_hidden) {
                draw_faded_lock(s, s->unlock_from, 1 - ease_in_out(elapsed / UNLOCK_MS));
            } else if (s->is_splash_lock) {
                // From where the lock got to back to the full-screen splash, then the splash fades.
                draw_faded_lock(s, s->unlock_from * (1 - ease_in_out(elapsed / UNLOCK_MS)),
                                1 - ease_in_out((elapsed - UNLOCK_MS) / SPLASH_FADE_MS));
            } else {
                draw_lock(s, 1 - ease_in_out(elapsed / UNLOCK_MS));
            }
            break;
        case PHASE_HIDDEN: draw_warnings(s, now); break;
    }
    if (s->dump_path[0]) {
        SDL_Surface *frame = SDL_RenderReadPixels(s->renderer, NULL);
        if (!frame || !SDL_SaveBMP(frame, s->dump_path)) SDL_Log("dump %s: %s", s->dump_path, SDL_GetError());
        SDL_DestroySurface(frame);
        s->dump_path[0] = '\0';
    }
    SDL_RenderPresent(s->renderer);
}

static TTF_Font *open_font(const char *path, float size) {
    TTF_Font *font = TTF_OpenFont(path, size);
    if (!font) {
        SDL_Log("font %s: %s", path, SDL_GetError());
        exit(1);
    }
    return font;
}

int main(int argc, char **argv) {
    if (argc != 3) {
        fprintf(stderr, "usage: %s FONT.ttf CLOCK_FONT.ttf\n", argv[0]);
        return 2;
    }
    // The sound player is not waited for: the kernel reaps it.
    signal(SIGCHLD, SIG_IGN);
    SDL_SetHint(SDL_HINT_VIDEO_DRIVER, "x11");
    if (!SDL_Init(SDL_INIT_VIDEO) || !TTF_Init()) {
        SDL_Log("init: %s", SDL_GetError());
        return 1;
    }
    const SDL_DisplayMode *mode = SDL_GetCurrentDisplayMode(SDL_GetPrimaryDisplay());
    if (!mode) {
        SDL_Log("display mode: %s", SDL_GetError());
        return 1;
    }
    LockScreen s = {.w = (float)mode->w,
                    .h = (float)mode->h,
                    .colour = {90, 90, 110, 255},
                    .sounds = {SOUND_DIR "/boot.wav", SOUND_DIR "/lock.wav", SOUND_DIR "/unlock.wav"},
                    .boot_sound_hit_ms = BOOT_SOUND_HIT_MS};
    s.window = SDL_CreateWindow("gamekid-lockscreen", mode->w, mode->h,
                                SDL_WINDOW_HIDDEN | SDL_WINDOW_BORDERLESS | SDL_WINDOW_TRANSPARENT);
    if (!s.window) {
        SDL_Log("window: %s", SDL_GetError());
        return 1;
    }
    s.splash_display = XOpenDisplay(NULL);
    if (!s.splash_display) SDL_Log("no X display of our own: \"lock splash\" won't wait for the splash");
    s.renderer = SDL_CreateRenderer(s.window, NULL);
    if (!s.renderer) {
        SDL_Log("renderer: %s", SDL_GetError());
        return 1;
    }
    // After the renderer: a property set before SDL_CreateRenderer is gone afterwards (SDL 3), and
    // gamescope then shows the window as a plain one, under the newest window.
    set_overlay_property(s.window);
    SDL_SetRenderVSync(s.renderer, 1);
    SDL_SetRenderDrawBlendMode(s.renderer, SDL_BLENDMODE_BLEND);
    SDL_Surface *pixel = SDL_CreateSurface(1, 1, SDL_PIXELFORMAT_ARGB8888);
    SDL_FillSurfaceRect(pixel, NULL, 0xffffffff);
    s.white = SDL_CreateTextureFromSurface(s.renderer, pixel);
    SDL_DestroySurface(pixel);
    s.font_huge = open_font(argv[1], 96);
    s.font_big = open_font(argv[1], 56);
    s.font_mid = open_font(argv[1], 26);
    s.font_small = open_font(argv[1], 22);
    s.font_clock = TTF_OpenFont(argv[2], CLOCK_SIZE_PX);
    if (!s.font_clock) {
        SDL_Log("clock font %s: %s", argv[2], SDL_GetError());
        s.font_clock = open_font(argv[1], CLOCK_SIZE_PX);
    }

    bool is_running = true;
    while (is_running) {
        SDL_Event event;
        while (SDL_PollEvent(&event))
            if (event.type == SDL_EVENT_QUIT) is_running = false;
        if (!read_commands(&s)) is_running = false;
        draw(&s);
        if (!s.is_mapped) SDL_Delay(16);  // no vsync to pace the loop while hidden
    }
    return 0;
}
