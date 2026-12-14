// gamekid-lockscreen FONT.ttf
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
//   action LABEL KEY    bottom-right action: LABEL, then KEY in a ring ("action CLOSE A");
//                       no argument hides it
//   hold MS             the action's key is held: its ring fills over MS ms (0: released, empties it)
//   lock                animate in: the screenshot shrinks into a card over its own blurred copy
//   card hide           fade the card out (the game it showed was closed)
//   unlock              animate out: the card grows back to full screen, then the overlay clears;
//                       without a card, the whole overlay fades out
//   badge TEXT          small time badge in the top right corner while playing (empty hides it)
//   countdown N         big countdown number while playing (0 hides it)
//   dump PATH.bmp       save the next drawn frame (for checking the look without a screen)
//   quit
//
// The lock animation starts from the exact frame that the frozen game shows, so the overlay
// appears without a visible change; the unlock animation ends on it, so the overlay can vanish
// in one frame just before the game thaws. The window is transparent (per-pixel alpha) and
// unmapped while there is nothing to draw.
//
// Gamescope only treats a window as an external overlay if GAMESCOPE_EXTERNAL_OVERLAY is set
// before the window is mapped, so the window is created hidden and shown after the property.
//
// Build: cc -O2 -Wall -Wextra -o gamekid-lockscreen lockscreen.c $(pkg-config --cflags --libs sdl3 sdl3-ttf x11) -lm

#include <SDL3/SDL.h>
#include <SDL3_ttf/SDL_ttf.h>
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <errno.h>
#include <math.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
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
#define COUNTDOWN_PULSE_MS 400
#define COUNTDOWN_RADIUS_PX 64.0f
#define RING_SEGMENTS 72          // per full turn
#define KEY_RADIUS_PX 24.0f       // the action key's ring
#define KEY_RING_PX 5.0f
#define ACTION_MARGIN_PX 40.0f

typedef enum { PHASE_HIDDEN, PHASE_LOCKING, PHASE_LOCKED, PHASE_UNLOCKING } Phase;

typedef struct {
    char text[TEXT_MAX];
    SDL_Texture *texture;  // rendered lazily, freed when the text or colour changes
} Label;

typedef struct {
    SDL_Window *window;
    SDL_Renderer *renderer;
    TTF_Font *font_big, *font_mid, *font_small, *font_huge;
    float w, h;
    SDL_Texture *shot, *blurred, *white;
    SDL_FRect content;  // the screenshot without its black borders (pillarbox of a 4:3 game)
    Label title, name, action, action_key, badge, countdown;
    Label lines[INFO_LINES];
    SDL_Color colour;
    Uint64 hold_start_ms, hold_ms;  // hold_ms 0: the action key isn't held
    Phase phase;
    Uint64 phase_start_ms, countdown_start_ms;
    bool is_mapped;
    bool is_card_hidden;
    float opacity;  // of the whole window (_NET_WM_WINDOW_OPACITY, which gamescope applies)
    Uint64 card_hidden_ms;
    char dump_path[TEXT_MAX];  // empty unless a dump was requested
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

static SDL_Texture *label_texture(LockScreen *s, Label *label, TTF_Font *font, SDL_Color colour) {
    if (label->texture || label->text[0] == '\0') return label->texture;
    SDL_Surface *surface = TTF_RenderText_Blended(font, label->text, 0, colour);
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
                        float alpha) {
    SDL_Texture *texture = label_texture(s, label, font, colour);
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

static void load_shot(LockScreen *s, const char *path) {
    SDL_Surface *loaded = SDL_LoadPNG(path);
    SDL_Surface *surface = loaded ? SDL_ConvertSurface(loaded, SDL_PIXELFORMAT_ARGB8888) : NULL;
    SDL_DestroySurface(loaded);
    if (!surface) {
        SDL_Log("screenshot %s: %s", path, SDL_GetError());
        return;
    }
    s->content = content_rect(surface);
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

static void set_opacity(LockScreen *s, float opacity) {
    if (opacity == s->opacity) return;
    s->opacity = opacity;
    SDL_SetWindowOpacity(s->window, opacity);
}

static void start_phase(LockScreen *s, Phase phase) {
    s->phase = phase;
    s->phase_start_ms = SDL_GetTicks();
}

static void handle_command(LockScreen *s, char *line) {
    char *argument = strchr(line, ' ');
    if (argument) *argument++ = '\0';
    else argument = "";
    if (strcmp(line, "shot") == 0) load_shot(s, argument);
    else if (strcmp(line, "title") == 0) label_set(&s->title, argument);
    else if (strcmp(line, "name") == 0) label_set(&s->name, argument);
    else if (strcmp(line, "action") == 0) {
        char *key = strrchr(argument, ' ');
        if (key) *key++ = '\0';
        label_set(&s->action, key ? argument : "");
        label_set(&s->action_key, key ? key : "");
        s->hold_ms = 0;
    }
    else if (strcmp(line, "badge") == 0) label_set(&s->badge, argument);
    else if (strcmp(line, "hold") == 0) {
        s->hold_ms = strtoull(argument, NULL, 10);
        s->hold_start_ms = SDL_GetTicks();
    }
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
        s->is_card_hidden = false;
        start_phase(s, PHASE_LOCKING);
    } else if (strcmp(line, "card") == 0) {
        if (strcmp(argument, "hide") != 0) {
            SDL_Log("card takes \"hide\": %s", argument);
            return;
        }
        s->is_card_hidden = true;
        s->card_hidden_ms = SDL_GetTicks();
    } else if (strcmp(line, "unlock") == 0) {
        if (s->phase == PHASE_LOCKING || s->phase == PHASE_LOCKED) start_phase(s, PHASE_UNLOCKING);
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

// The action at the bottom right: its label, then its key in a ring that fills while it is held.
static void draw_action(LockScreen *s, float alpha) {
    SDL_Color white = {255, 255, 255, 255}, dim = {255, 255, 255, 70};
    SDL_Texture *key = label_texture(s, &s->action_key, s->font_mid, white);
    if (!key) return;
    float cx = s->w - ACTION_MARGIN_PX - KEY_RADIUS_PX, cy = s->h - ACTION_MARGIN_PX - KEY_RADIUS_PX;
    float progress = 0;
    if (s->hold_ms > 0) progress = SDL_clamp((float)(SDL_GetTicks() - s->hold_start_ms) / s->hold_ms, 0, 1);
    draw_ring(s, cx, cy, KEY_RADIUS_PX - KEY_RING_PX, KEY_RADIUS_PX, 0, 2 * SDL_PI_F, dim, alpha);
    draw_ring(s, cx, cy, 0, (KEY_RADIUS_PX - KEY_RING_PX) * progress, 0, 2 * SDL_PI_F, s->colour, alpha * 0.6f);
    draw_ring(s, cx, cy, KEY_RADIUS_PX - KEY_RING_PX, KEY_RADIUS_PX, 0, 2 * SDL_PI_F * progress, s->colour, alpha);
    float tw, th;
    SDL_GetTextureSize(key, &tw, &th);
    SDL_SetTextureAlphaModFloat(key, alpha);
    SDL_FRect dst = {cx - tw / 2, cy - th / 2, tw, th};
    SDL_RenderTexture(s->renderer, key, NULL, &dst);
    SDL_Texture *label = label_texture(s, &s->action, s->font_mid, white);
    if (!label) return;
    SDL_GetTextureSize(label, &tw, &th);
    SDL_SetTextureAlphaModFloat(label, alpha);
    dst = (SDL_FRect){cx - KEY_RADIUS_PX - 12 - tw, cy - th / 2, tw, th};
    SDL_RenderTexture(s->renderer, label, NULL, &dst);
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

// The lock screen at progress t (0 = the bare screenshot, 1 = card + panel).
static void draw_lock(LockScreen *s, float t) {
    SDL_Renderer *r = s->renderer;
    SDL_SetTextureAlphaModFloat(s->shot, 1);
    SDL_RenderTexture(r, s->shot, NULL, NULL);
    SDL_SetTextureAlphaModFloat(s->blurred, t);
    SDL_RenderTexture(r, s->blurred, NULL, NULL);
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
    SDL_Color white = {255, 255, 255, 255}, grey = {200, 200, 210, 255};
    bool has_name = s->name.text[0] != '\0';
    y += draw_label(s, &s->title, has_name ? s->font_mid : s->font_big, has_name ? grey : white, x, y, text_t) + 4;
    y += draw_label(s, &s->name, s->font_big, s->colour, x, y, text_t) + 10;
    for (int i = 0; i < INFO_LINES; i++)
        y += draw_label(s, &s->lines[i], s->font_mid, white, x, y, text_t) + 6;

    draw_action(s, text_t);
}

static void draw_warnings(LockScreen *s, Uint64 now) {
    SDL_Renderer *r = s->renderer;
    SDL_Texture *badge = label_texture(s, &s->badge, s->font_small, (SDL_Color){255, 255, 255, 255});
    if (badge) {
        float tw, th;
        SDL_GetTextureSize(badge, &tw, &th);
        SDL_FRect back = {s->w - tw - 48, 16, tw + 32, th + 10};
        draw_pill(s, back, s->colour, 0.85f);
        SDL_SetTextureAlphaModFloat(badge, 1);
        SDL_FRect dst = {back.x + 16, back.y + 5, tw, th};
        SDL_RenderTexture(r, badge, NULL, &dst);
    }
    SDL_Texture *number = label_texture(s, &s->countdown, s->font_huge, (SDL_Color){255, 255, 255, 255});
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
    float elapsed = (float)(now - s->phase_start_ms);
    bool is_warning = s->badge.text[0] || s->countdown.text[0];
    if (s->phase == PHASE_LOCKING && elapsed >= LOCK_MS) s->phase = PHASE_LOCKED;
    if (s->phase == PHASE_UNLOCKING && elapsed >= UNLOCK_MS) s->phase = PHASE_HIDDEN;

    if (s->phase == PHASE_HIDDEN) set_opacity(s, 1);
    set_mapped(s, s->phase != PHASE_HIDDEN || is_warning);
    if (!s->is_mapped) return;

    SDL_SetRenderDrawColor(s->renderer, 0, 0, 0, 0);
    SDL_RenderClear(s->renderer);
    switch (s->phase) {
        case PHASE_LOCKING: draw_lock(s, ease_in_out(elapsed / LOCK_MS)); break;
        case PHASE_LOCKED: draw_lock(s, 1); break;
        case PHASE_UNLOCKING:
            if (s->is_card_hidden) {
                set_opacity(s, 1 - ease_in_out(elapsed / UNLOCK_MS));
                draw_lock(s, 1);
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
    if (argc != 2) {
        fprintf(stderr, "usage: %s FONT.ttf\n", argv[0]);
        return 2;
    }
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
    LockScreen s = {.w = (float)mode->w, .h = (float)mode->h, .colour = {90, 90, 110, 255}, .opacity = 1};
    s.window = SDL_CreateWindow("gamekid-lockscreen", mode->w, mode->h,
                                SDL_WINDOW_HIDDEN | SDL_WINDOW_BORDERLESS | SDL_WINDOW_TRANSPARENT);
    if (!s.window) {
        SDL_Log("window: %s", SDL_GetError());
        return 1;
    }
    set_overlay_property(s.window);
    s.renderer = SDL_CreateRenderer(s.window, NULL);
    if (!s.renderer) {
        SDL_Log("renderer: %s", SDL_GetError());
        return 1;
    }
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
