#!/usr/bin/env python3
"""Real Linux ext4 E2E gate for PengVIn ABI 1.8 (.so dlopen + concurrent config + live tar.gz hot-swap).

Usage (inside Linux / WSL2 on a case-sensitive ext4 filesystem):
  python3 scripts/verify_pengvin_linux_e2e.py --archive <LeonidaSub-linux-x64.tar.gz> --sums <SHA256SUMS.txt>
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import http.server
import io
import json
import os
import re
import shutil
import sqlite3
import stat
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import tomllib
from contextlib import closing
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PENGVIN_SO = "pengvin/leonidasub/libleonidasub_pengvin.so"
MAX_GLIBC = (2, 39)

C_HOST_SRC = r"""
#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef struct {
    const uint8_t *data;
    size_t len;
} Utf8;

typedef struct { uint8_t vk; uint8_t modifiers; } KeyChord;
typedef struct { uint32_t buttons; } PadChord;
typedef uint32_t ActionId;
typedef uint32_t ConfigId;
typedef void (*ActionFn)(size_t user, ActionId id);
typedef void (*ConfigBoolFn)(size_t user, ConfigId id, bool value);
typedef void (*ConfigIntFn)(size_t user, ConfigId id, int64_t value);
typedef void (*ConfigFloatFn)(size_t user, ConfigId id, double value);
typedef void (*ConfigChoiceFn)(size_t user, ConfigId id, uint32_t index);
typedef void (*ConfigButtonFn)(size_t user, ConfigId id);

typedef struct {
    uint32_t size;
    Utf8 id;
    Utf8 label;
    Utf8 description;
    KeyChord default_key;
    bool consume;
    PadChord default_pad;
    ActionFn callback;
    size_t user;
} ActionDesc;

typedef struct {
    size_t ctx;
    ActionId (*reg)(size_t ctx, const ActionDesc *desc);
} ActionsApi;

typedef struct {
    size_t ctx;
    bool (*is_down)(size_t, ActionId);
    bool (*get_binding)(size_t, ActionId, KeyChord *, PadChord *);
    size_t (*format_binding)(size_t, ActionId, uint8_t *, size_t);
} ActionsExtApi;

typedef struct {
    size_t ctx;
    ConfigId (*register_bool)(size_t, Utf8, Utf8, Utf8, bool, ConfigBoolFn, size_t);
    ConfigId (*register_int)(size_t, Utf8, Utf8, Utf8, int64_t, int64_t, int64_t, int64_t, ConfigIntFn, size_t);
    ConfigId (*register_float)(size_t, Utf8, Utf8, Utf8, double, double, double, double, ConfigFloatFn, size_t);
    ConfigId (*register_choice)(size_t, Utf8, Utf8, Utf8, const Utf8 *, size_t, uint32_t, ConfigChoiceFn, size_t);
    ConfigId (*register_button)(size_t, Utf8, Utf8, Utf8, ConfigButtonFn, size_t);
    bool (*get_bool)(size_t, ConfigId);
    bool (*set_bool)(size_t, ConfigId, bool);
    int64_t (*get_int)(size_t, ConfigId);
    bool (*set_int)(size_t, ConfigId, int64_t);
    double (*get_float)(size_t, ConfigId);
    bool (*set_float)(size_t, ConfigId, double);
    uint32_t (*get_choice)(size_t, ConfigId);
    bool (*set_choice)(size_t, ConfigId, uint32_t);
} ConfigApi;

typedef struct {
    uint64_t (*resolve)(Utf8);
    bool (*exists)(uint64_t);
    bool (*invoke)(uint64_t, const uint64_t *, size_t, uint64_t *, size_t);
    bool (*on_script_thread)(void);
    size_t (*script_thread)(void);
} NativesApi;

typedef struct {
    bool (*read)(size_t, uint8_t *, size_t);
    bool (*write)(size_t, const uint8_t *, size_t);
    bool (*is_readable)(size_t, size_t);
    size_t (*find_pattern)(size_t, size_t, Utf8);
    bool (*call_win64)(size_t, const uint64_t *, size_t, uint64_t *, uint32_t *);
    size_t (*title_tls_block)(void);
    uint32_t (*win32_tid)(void);
} MemoryApi;

typedef struct {
    size_t ctx;
    bool (*run_guarded)(size_t, void (*)(size_t), size_t, uint32_t *, size_t *);
    size_t (*current_script_thread)(size_t);
    uint64_t (*register_script_observer)(size_t, bool (*)(size_t, size_t, uint32_t), size_t);
    bool (*unregister_script_observer)(size_t, uint64_t);
    bool (*patch_live)(size_t, size_t, const uint8_t *, const uint8_t *, size_t);
    void (*output_size)(size_t, uint32_t *, uint32_t *);
} MemoryExtApi;

typedef struct {
    size_t ctx;
    size_t fns[7];
} HooksApi;

typedef struct {
    uint32_t buttons;
    float left_trigger, right_trigger, left_x, left_y, right_x, right_y;
} Pad;

typedef struct {
    size_t ctx;
    bool (*focus)(size_t, bool);
    void (*block_title)(size_t, uint32_t);
    bool (*is_key_down)(uint8_t);
    bool (*pad_state)(uint32_t, Pad *);
    uint8_t (*pad_vendor)(uint32_t);
    bool (*pointer_pos)(float *, float *);
    void (*set_cursor_visible)(size_t, bool);
    bool (*window_focused)(void);
} InputApi;

typedef struct {
    size_t ctx;
    uint32_t (*mouse_buttons)(size_t);
    size_t remaining[3];
} InputMoreApi;

typedef struct {
    uint32_t size;
    uint32_t owner;
    size_t base;
    size_t allocation_base;
    uint64_t region_size;
    uint32_t state;
    uint32_t protect;
    uint32_t allocation_protect;
    uint32_t kind;
} MemoryRegion;

typedef struct {
    size_t ctx;
    bool (*query)(size_t, size_t, MemoryRegion *);
} RegionsApi;

typedef struct {
    uint32_t abi_version;
    uint32_t size;
    size_t title_base;
    uint32_t title_image_size;
    uint32_t title_timestamp;
    Utf8 mod_id;
    Utf8 data_dir;
    size_t ctx;
    void (*log)(size_t, uint8_t, Utf8);
    void (*toast)(size_t, Utf8, uint32_t);
    ActionsApi actions;
    ConfigApi config;
    NativesApi natives;
    MemoryApi memory;
    HooksApi hooks;
    InputApi input;
    size_t audio[22];
    size_t events[4];
    size_t world[7];
    Utf8 mod_dir;
    ActionsExtApi actions_ext;
    MemoryExtApi memory_ext;
    size_t gpu_ext[16];
    size_t fibers[4];
    size_t draw2d[10];
    size_t input_ext[7];
    size_t natives_ext[4];
    size_t texture_layers[4];
    size_t screens[4];
    size_t programs[2];
    bool (*register_command)(size_t, const uint8_t *);
    Utf8 title_dir;
    size_t session[5];
    RegionsApi regions;
    size_t detours[5];
    size_t code[7];
    InputMoreApi input_more;
    size_t pause_menu[3];
    size_t native_watch[3];
    size_t keyboard[4];
    size_t net[2];
    size_t saves[4];
    size_t detours_more[2];
    size_t window[3];
    size_t http[3];
    size_t phone[10];
    size_t files[3];
} HostApi;

typedef void (*ShapeFn)(size_t, float, float, float, float, float, float, float, float, float);
typedef void (*OutlineFn)(size_t, float, float, float, float, float, float, float, float, float, float);

typedef struct {
    uint32_t size;
    size_t ctx;
    float width;
    float height;
    ShapeFn rect;
    OutlineFn outline;
    ShapeFn line;
    void (*text)(size_t, float, float, Utf8, float, float, float, float, float, int32_t);
    void (*measure)(size_t, Utf8, float, float *, float *);
    int32_t (*image)(size_t, Utf8, float, float, float, float, float, float, float, float);
    void (*push_clip)(size_t, float, float, float, float);
    void (*pop_clip)(size_t);
    uint32_t (*canvas_create)(size_t, uint32_t, uint32_t);
    int32_t (*canvas_update)(size_t, uint32_t, const uint8_t *, size_t, uint32_t);
    int32_t (*canvas_draw)(size_t, uint32_t, float, float, float, float, float, float, float, float);
    void (*canvas_destroy)(size_t, uint32_t);
    int32_t (*image_add)(size_t, Utf8, float, float, float, float, float, float, float, float);
    int32_t (*image_release)(size_t, Utf8);
    int32_t (*image_load_memory)(size_t, uint64_t, const uint8_t *, size_t, uint32_t *, uint32_t *);
    int32_t (*image_draw_memory)(size_t, uint64_t, float, float, float, float, float, float, float, float, int32_t);
    int32_t (*image_release_memory)(size_t, uint64_t);
    int32_t (*canvas_update_rect)(size_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, const uint8_t *, size_t, uint32_t);
    int32_t (*canvas_draw_add)(size_t, uint32_t, float, float, float, float, float, float, float, float);
    void (*circle)(size_t, float, float, float, float, float, float, float, float);
    void (*triangle)(size_t, float, float, float, float, float, float, float, float, float, float);
    void (*rect_gradient)(size_t, float, float, float, float, const float *);
    void (*draw_mesh)(size_t, uint32_t, const void *, size_t, const uint32_t *, size_t);
} Overlay;

typedef struct {
    uint32_t size;
    size_t user;
    void (*tick)(size_t user, uint32_t frame, double dt, bool player_ready);
    void (*overlay)(size_t user, const Overlay *surface);
    bool (*on_key)(size_t user, uint8_t vk, bool down, uint16_t repeats, uint8_t modifiers);
    bool (*on_mouse)(size_t user, uint8_t buttons, int32_t dx, int32_t dy, int32_t wheel);
    uint32_t (*on_gamepad)(size_t user, uint32_t slot, bool connected, Pad *pad);
    void (*shutdown)(size_t user);
} ModCallbacks;

_Static_assert(sizeof(Utf8) == 16, "Utf8 size");
_Static_assert(sizeof(MemoryRegion) == 48, "MemoryRegion size");
_Static_assert(sizeof(ActionsApi) == 16, "ActionsApi size");
_Static_assert(sizeof(ConfigApi) == 112, "ConfigApi size");
_Static_assert(sizeof(NativesApi) == 40, "NativesApi size");
_Static_assert(sizeof(MemoryApi) == 56, "MemoryApi size");
_Static_assert(sizeof(HooksApi) == 64, "HooksApi size");
_Static_assert(sizeof(InputApi) == 72, "InputApi size");
_Static_assert(offsetof(HostApi, input_more) == 1392, "HostApi.input_more offset");
_Static_assert(offsetof(HostApi, mod_dir) == 704, "HostApi.mod_dir offset");
_Static_assert(offsetof(HostApi, regions) == 1280, "HostApi.regions offset");
_Static_assert(sizeof(HostApi) == 1728, "HostApi size");
_Static_assert(sizeof(ModCallbacks) == 64, "ModCallbacks size");
_Static_assert(offsetof(Overlay, rect) == 24, "Overlay.rect offset");

static atomic_int g_db_ready_initial = 0;
static atomic_int g_db_ready_ru = 0;
static atomic_int g_updater_failed = 0;
static atomic_uint g_canvas_next = 1;
static atomic_size_t g_canvas_draws = 0;
static atomic_size_t g_nonzero_pixels = 0;

static ActionId g_next_action_id = 1;
static ActionId g_preview_action_id = 0;
static ActionFn g_preview_action_cb = NULL;
static size_t g_preview_action_user = 0;

static ConfigId g_next_cfg_id = 1;
static ConfigId g_enabled_cfg_id = 0;
static ConfigBoolFn g_enabled_cb = NULL;
static size_t g_enabled_user = 0;

static ConfigId g_lang_cfg_id = 0;
static ConfigChoiceFn g_lang_cb = NULL;
static size_t g_lang_user = 0;
static int g_ru_index = -1;

static bool utf8_eq(Utf8 u, const char *lit) {
    size_t n = strlen(lit);
    return u.data != NULL && u.len == n && memcmp(u.data, lit, n) == 0;
}

static void host_log(size_t ctx, uint8_t level, Utf8 msg) {
    (void)ctx;
    char buf[1024];
    size_t n = msg.len < sizeof(buf) - 1 ? msg.len : sizeof(buf) - 1;
    if (msg.data && n > 0) memcpy(buf, msg.data, n);
    buf[n] = '\0';
    fprintf(stderr, "[host level=%u] %s\n", (unsigned)level, buf);
    if (strstr(buf, "DB Ready:")) {
        atomic_store(&g_db_ready_initial, 1);
    }
    if (strstr(buf, "DB Ready: lang=ru")) {
        atomic_store(&g_db_ready_ru, 1);
    }
    if (strstr(buf, "Updater: failed")) {
        atomic_store(&g_updater_failed, 1);
    }
}

static void host_toast(size_t ctx, Utf8 msg, uint32_t ms) {
    (void)ctx; (void)msg; (void)ms;
}

static ActionId host_reg_action(size_t ctx, const ActionDesc *desc) {
    (void)ctx;
    ActionId id = g_next_action_id++;
    if (desc && utf8_eq(desc->id, "leonidasub.preview")) {
        g_preview_action_id = id;
        g_preview_action_cb = desc->callback;
        g_preview_action_user = desc->user;
    }
    return id;
}

static ConfigId host_reg_bool(size_t ctx, Utf8 key, Utf8 l, Utf8 d, bool def, ConfigBoolFn cb, size_t user) {
    (void)ctx; (void)l; (void)d; (void)def;
    ConfigId id = g_next_cfg_id++;
    if (utf8_eq(key, "enabled")) {
        g_enabled_cfg_id = id;
        g_enabled_cb = cb;
        g_enabled_user = user;
    }
    return id;
}

static ConfigId host_reg_int(size_t ctx, Utf8 k, Utf8 l, Utf8 d, int64_t v, int64_t mn, int64_t mx, int64_t st, ConfigIntFn cb, size_t u) {
    (void)ctx; (void)k; (void)l; (void)d; (void)v; (void)mn; (void)mx; (void)st; (void)cb; (void)u;
    return g_next_cfg_id++;
}
static ConfigId host_reg_float(size_t ctx, Utf8 k, Utf8 l, Utf8 d, double v, double mn, double mx, double st, ConfigFloatFn cb, size_t u) {
    (void)ctx; (void)k; (void)l; (void)d; (void)v; (void)mn; (void)mx; (void)st; (void)cb; (void)u;
    return g_next_cfg_id++;
}
static ConfigId host_reg_choice(size_t ctx, Utf8 key, Utf8 l, Utf8 d, const Utf8 *opts, size_t count, uint32_t def, ConfigChoiceFn cb, size_t user) {
    (void)ctx; (void)l; (void)d; (void)def;
    ConfigId id = g_next_cfg_id++;
    if (utf8_eq(key, "subtitle_language")) {
        g_lang_cfg_id = id;
        g_lang_cb = cb;
        g_lang_user = user;
        for (size_t i = 0; i < count; i++) {
            if (utf8_eq(opts[i], "ru")) {
                g_ru_index = (int)i;
            }
        }
    }
    return id;
}
static ConfigId host_reg_button(size_t ctx, Utf8 k, Utf8 l, Utf8 d, ConfigButtonFn cb, size_t u) {
    (void)ctx; (void)k; (void)l; (void)d; (void)cb; (void)u;
    return g_next_cfg_id++;
}
static bool host_get_bool(size_t c, ConfigId id) { (void)c; (void)id; return true; }
static bool host_set_bool(size_t c, ConfigId id, bool v) { (void)c; (void)id; (void)v; return true; }
static int64_t host_get_int(size_t c, ConfigId id) { (void)c; (void)id; return 0; }
static bool host_set_int(size_t c, ConfigId id, int64_t v) { (void)c; (void)id; (void)v; return true; }
static double host_get_float(size_t c, ConfigId id) { (void)c; (void)id; return 0.0; }
static bool host_set_float(size_t c, ConfigId id, double v) { (void)c; (void)id; (void)v; return true; }
static uint32_t host_get_choice(size_t c, ConfigId id) { (void)c; (void)id; return 0; }
static bool host_set_choice(size_t c, ConfigId id, uint32_t v) { (void)c; (void)id; (void)v; return true; }

static uint64_t nat_resolve(Utf8 n) { (void)n; return 0; }
static bool nat_exists(uint64_t h) { (void)h; return false; }
static bool nat_invoke(uint64_t h, const uint64_t *a, size_t ac, uint64_t *r, size_t rc) { (void)h; (void)a; (void)ac; (void)r; (void)rc; return false; }
static bool nat_on_script(void) { return true; }
static size_t nat_script_thread(void) { return 0; }

static bool mem_read(size_t a, uint8_t *o, size_t l) { (void)a; (void)o; (void)l; return false; }
static bool mem_write(size_t a, const uint8_t *d, size_t l) { (void)a; (void)d; (void)l; return false; }
static bool mem_readable(size_t a, size_t l) { (void)a; (void)l; return false; }
static size_t mem_find(size_t s, size_t l, Utf8 p) { (void)s; (void)l; (void)p; return 0; }
static bool mem_call(size_t f, const uint64_t *a, size_t ac, uint64_t *r, uint32_t *s) { (void)f; (void)a; (void)ac; (void)r; (void)s; return false; }
static size_t mem_tls(void) { return 0; }
static uint32_t mem_tid(void) { return 1; }

static bool act_is_down(size_t c, ActionId id) { (void)c; (void)id; return false; }
static bool act_get_binding(size_t c, ActionId id, KeyChord *k, PadChord *p) { (void)c; (void)id; (void)k; (void)p; return false; }
static size_t act_fmt_binding(size_t c, ActionId id, uint8_t *b, size_t cap) { (void)c; (void)id; (void)b; (void)cap; return 0; }

static bool mext_run_guarded(size_t c, void (*f)(size_t), size_t a, uint32_t *s, size_t *ad) { (void)c; (void)f; (void)a; (void)s; (void)ad; return false; }
static size_t mext_cur_thread(size_t c) { (void)c; return 0; }
static uint64_t mext_reg_obs(size_t c, bool (*cb)(size_t, size_t, uint32_t), size_t u) { (void)c; (void)cb; (void)u; return 0; }
static bool mext_unreg_obs(size_t c, uint64_t h) { (void)c; (void)h; return false; }
static bool mext_patch(size_t c, size_t a, const uint8_t *e, const uint8_t *n, size_t l) { (void)c; (void)a; (void)e; (void)n; (void)l; return false; }
static void mext_output_size(size_t c, uint32_t *w, uint32_t *h) { (void)c; *w = 1920; *h = 1080; }

static bool focus_held, cursor_visible;
static uint32_t mouse_buttons, blocked;
static float pointer_x = 960.0f, pointer_y = 800.0f;
static bool inp_focus(size_t c, bool a) { (void)c; focus_held = a; return true; }
static void inp_block(size_t c, uint32_t m) { (void)c; blocked = m; }
static bool inp_key(uint8_t vk) { (void)vk; return false; }
static bool inp_pad(uint32_t s, Pad *p) { (void)s; (void)p; return false; }
static uint8_t inp_vendor(uint32_t s) { (void)s; return 0; }
static bool inp_ptr(float *x, float *y) { *x = pointer_x; *y = pointer_y; return true; }
static uint32_t inp_buttons(size_t c) { (void)c; return mouse_buttons; }
static void inp_cursor(size_t c, bool v) { (void)c; cursor_visible = v; }
static bool inp_focused(void) { return true; }
static bool reg_query(size_t c, size_t a, MemoryRegion *o) { (void)c; (void)a; (void)o; return false; }

static void ov_shape(size_t c, float a, float b, float w, float h, float r, float g, float bl, float al, float rad) {
    (void)c; (void)a; (void)b; (void)w; (void)h; (void)r; (void)g; (void)bl; (void)al; (void)rad;
}
static void ov_outline(size_t c, float a, float b, float w, float h, float r, float g, float bl, float al, float rad, float th) {
    (void)c; (void)a; (void)b; (void)w; (void)h; (void)r; (void)g; (void)bl; (void)al; (void)rad; (void)th;
}
static void ov_text(size_t c, float x, float y, Utf8 t, float s, float r, float g, float b, float a, int32_t al) {
    (void)c; (void)x; (void)y; (void)t; (void)s; (void)r; (void)g; (void)b; (void)a; (void)al;
}
static void ov_measure(size_t c, Utf8 t, float s, float *w, float *h) {
    (void)c; (void)t; (void)s; if (w) *w = 100.0f; if (h) *h = 20.0f;
}
static int32_t ov_image(size_t c, Utf8 p, float x, float y, float w, float h, float r, float g, float b, float a) {
    (void)c; (void)p; (void)x; (void)y; (void)w; (void)h; (void)r; (void)g; (void)b; (void)a; return 1;
}
static void ov_push_clip(size_t c, float x, float y, float w, float h) { (void)c; (void)x; (void)y; (void)w; (void)h; }
static void ov_pop_clip(size_t c) { (void)c; }
static uint32_t ov_canvas_create(size_t c, uint32_t w, uint32_t h) {
    (void)c; (void)w; (void)h;
    return atomic_fetch_add(&g_canvas_next, 1);
}
static int32_t ov_canvas_update(size_t c, uint32_t id, const uint8_t *rgba, size_t len, uint32_t stride) {
    (void)c; (void)id; (void)stride;
    if (rgba && len >= 4) {
        size_t nz = 0;
        for (size_t i = 3; i < len; i += 4) {
            if (rgba[i] > 0) nz++;
        }
        atomic_fetch_add(&g_nonzero_pixels, nz);
    }
    return 1;
}
static int32_t ov_canvas_draw(size_t c, uint32_t id, float x, float y, float w, float h, float r, float g, float b, float a) {
    (void)c; (void)id; (void)x; (void)y; (void)w; (void)h; (void)r; (void)g; (void)b; (void)a;
    atomic_fetch_add(&g_canvas_draws, 1);
    return 1;
}
static void ov_canvas_destroy(size_t c, uint32_t id) { (void)c; (void)id; }
static int32_t ov_img_rel(size_t c, Utf8 p) { (void)c; (void)p; return 1; }
static int32_t ov_img_load_mem(size_t c, uint64_t k, const uint8_t *d, size_t l, uint32_t *w, uint32_t *h) {
    (void)c; (void)k; (void)d; (void)l; (void)w; (void)h; return 1;
}
static int32_t ov_img_draw_mem(size_t c, uint64_t k, float x, float y, float w, float h, float r, float g, float b, float a, int32_t m) {
    (void)c; (void)k; (void)x; (void)y; (void)w; (void)h; (void)r; (void)g; (void)b; (void)a; (void)m; return 1;
}
static int32_t ov_img_rel_mem(size_t c, uint64_t k) { (void)c; (void)k; return 1; }
static int32_t ov_canvas_update_rect(size_t c, uint32_t id, uint32_t x, uint32_t y, uint32_t w, uint32_t h, const uint8_t *d, size_t l, uint32_t s) {
    (void)c; (void)id; (void)x; (void)y; (void)w; (void)h; (void)d; (void)l; (void)s; return 1;
}
static void ov_circle(size_t c, float x, float y, float r, float cr, float cg, float cb, float ca, float th) {
    (void)c; (void)x; (void)y; (void)r; (void)cr; (void)cg; (void)cb; (void)ca; (void)th;
}
static void ov_triangle(size_t c, float x0, float y0, float x1, float y1, float x2, float y2, float cr, float cg, float cb, float ca) {
    (void)c; (void)x0; (void)y0; (void)x1; (void)y1; (void)x2; (void)y2; (void)cr; (void)cg; (void)cb; (void)ca;
}
static void ov_rect_grad(size_t c, float x, float y, float w, float h, const float *cols) {
    (void)c; (void)x; (void)y; (void)w; (void)h; (void)cols;
}
static void ov_draw_mesh(size_t c, uint32_t id, const void *v, size_t vc, const uint32_t *idx, size_t ic) {
    (void)c; (void)id; (void)v; (void)vc; (void)idx; (void)ic;
}

static void *ui_config_thread(void *arg) {
    (void)arg;
    for (int i = 0; i < 10; i++) {
        if (g_enabled_cb) {
            g_enabled_cb(g_enabled_user, g_enabled_cfg_id, false);
            usleep(2000);
            g_enabled_cb(g_enabled_user, g_enabled_cfg_id, true);
        }
        usleep(2000);
    }
    if (g_lang_cb && g_ru_index >= 0) {
        g_lang_cb(g_lang_user, g_lang_cfg_id, (uint32_t)g_ru_index);
    }
    return NULL;
}

int main(int argc, char **argv) {
    if (argc != 6) {
        fprintf(stderr, "Usage: %s <so> <mod_dir> <data_dir> <ready_file> <continue_file>\n", argv[0]);
        return 2;
    }
    const char *so_path = argv[1];
    const char *mod_dir = argv[2];
    const char *data_dir = argv[3];
    const char *ready_file = argv[4];
    const char *continue_file = argv[5];

    void *handle = dlopen(so_path, RTLD_NOW | RTLD_LOCAL);
    if (!handle) {
        fprintf(stderr, "dlopen failed: %s\n", dlerror());
        return 10;
    }
    typedef bool (*EntryFn)(const HostApi *, ModCallbacks *);
    EntryFn entry = (EntryFn)dlsym(handle, "pengvin_mod_entry");
    if (!entry) {
        fprintf(stderr, "dlsym pengvin_mod_entry failed: %s\n", dlerror());
        return 11;
    }

    HostApi api;
    memset(&api, 0, sizeof(api));
    api.abi_version = 1;
    api.size = (uint32_t)sizeof(HostApi);
    api.title_timestamp = 1794606036u;
    api.mod_id = (Utf8){(const uint8_t *)"leonidasub", 10};
    api.data_dir = (Utf8){(const uint8_t *)data_dir, strlen(data_dir)};
    api.mod_dir = (Utf8){(const uint8_t *)mod_dir, strlen(mod_dir)};
    api.log = host_log;
    api.toast = host_toast;
    api.actions.reg = host_reg_action;
    api.config.register_bool = host_reg_bool;
    api.config.register_int = host_reg_int;
    api.config.register_float = host_reg_float;
    api.config.register_choice = host_reg_choice;
    api.config.register_button = host_reg_button;
    api.config.get_bool = host_get_bool;
    api.config.set_bool = host_set_bool;
    api.config.get_int = host_get_int;
    api.config.set_int = host_set_int;
    api.config.get_float = host_get_float;
    api.config.set_float = host_set_float;
    api.config.get_choice = host_get_choice;
    api.config.set_choice = host_set_choice;
    api.natives.resolve = nat_resolve;
    api.natives.exists = nat_exists;
    api.natives.invoke = nat_invoke;
    api.natives.on_script_thread = nat_on_script;
    api.natives.script_thread = nat_script_thread;
    api.memory.read = mem_read;
    api.memory.write = mem_write;
    api.memory.is_readable = mem_readable;
    api.memory.find_pattern = mem_find;
    api.memory.call_win64 = mem_call;
    api.memory.title_tls_block = mem_tls;
    api.memory.win32_tid = mem_tid;
    api.input.focus = inp_focus;
    api.input.block_title = inp_block;
    api.input.is_key_down = inp_key;
    api.input.pad_state = inp_pad;
    api.input.pad_vendor = inp_vendor;
    api.input.pointer_pos = inp_ptr;
    api.input_more.mouse_buttons = inp_buttons;
    api.input.set_cursor_visible = inp_cursor;
    api.input.window_focused = inp_focused;
    api.actions_ext.is_down = act_is_down;
    api.actions_ext.get_binding = act_get_binding;
    api.actions_ext.format_binding = act_fmt_binding;
    api.memory_ext.run_guarded = mext_run_guarded;
    api.memory_ext.current_script_thread = mext_cur_thread;
    api.memory_ext.register_script_observer = mext_reg_obs;
    api.memory_ext.unregister_script_observer = mext_unreg_obs;
    api.memory_ext.patch_live = mext_patch;
    api.memory_ext.output_size = mext_output_size;
    api.regions.query = reg_query;

    ModCallbacks cbs;
    memset(&cbs, 0, sizeof(cbs));
    cbs.size = (uint32_t)sizeof(ModCallbacks);
    if (!entry(&api, &cbs) || cbs.user == 0 || !cbs.tick || !cbs.overlay || !cbs.on_key || !cbs.shutdown) {
        fprintf(stderr, "pengvin_mod_entry failed\n");
        return 12;
    }
    if (!g_preview_action_cb || !g_enabled_cb || !g_lang_cb || g_ru_index < 0) {
        fprintf(stderr, "missing expected host registrations (ru_index=%d)\n", g_ru_index);
        return 13;
    }

    Overlay ov;
    memset(&ov, 0, sizeof(ov));
    ov.size = (uint32_t)sizeof(Overlay);
    ov.width = 1920.0f;
    ov.height = 1080.0f;
    ov.rect = ov_shape;
    ov.outline = ov_outline;
    ov.line = ov_shape;
    ov.text = ov_text;
    ov.measure = ov_measure;
    ov.image = ov_image;
    ov.push_clip = ov_push_clip;
    ov.pop_clip = ov_pop_clip;
    ov.canvas_create = ov_canvas_create;
    ov.canvas_update = ov_canvas_update;
    ov.canvas_draw = ov_canvas_draw;
    ov.canvas_destroy = ov_canvas_destroy;
    ov.image_add = ov_image;
    ov.image_release = ov_img_rel;
    ov.image_load_memory = ov_img_load_mem;
    ov.image_draw_memory = ov_img_draw_mem;
    ov.image_release_memory = ov_img_rel_mem;
    ov.canvas_update_rect = ov_canvas_update_rect;
    ov.canvas_draw_add = ov_canvas_draw;
    ov.circle = ov_circle;
    ov.triangle = ov_triangle;
    ov.rect_gradient = ov_rect_grad;
    ov.draw_mesh = ov_draw_mesh;

    uint32_t frame = 1;
    for (int i = 0; i < 300 && !atomic_load(&g_db_ready_initial); i++) {
        cbs.tick(cbs.user, frame++, 0.016, true);
        usleep(10000);
    }
    if (!atomic_load(&g_db_ready_initial)) {
        fprintf(stderr, "timed out waiting for initial DB Ready on case-sensitive ext4\n");
        return 14;
    }

    g_preview_action_cb(g_preview_action_user, g_preview_action_id);
    cbs.tick(cbs.user, frame++, 0.016, true);
    cbs.overlay(cbs.user, &ov);
    size_t draws = atomic_load(&g_canvas_draws);
    size_t pixels = atomic_load(&g_nonzero_pixels);
    if (draws == 0 || pixels == 0) {
        fprintf(stderr, "overlay rendered no canvas pixels (draws=%zu, pixels=%zu)\n", draws, pixels);
        return 15;
    }

    cbs.tick(cbs.user, frame++, 0.016, true);
    if (!focus_held || !cursor_visible || !(blocked & (1 << 3))) {
        fprintf(stderr, "layout preview failed to isolate mouse input\n");
        return 22;
    }
    mouse_buttons = 1;
    cbs.tick(cbs.user, frame++, 0.016, true);
    pointer_x -= 192.0f;
    pointer_y -= 108.0f;
    cbs.tick(cbs.user, frame++, 0.016, true);
    cbs.overlay(cbs.user, &ov);
    mouse_buttons = 0;
    cbs.tick(cbs.user, frame++, 0.016, true);
    mouse_buttons = 1;
    cbs.tick(cbs.user, frame++, 0.016, true);
    pointer_y -= 108.0f;
    cbs.tick(cbs.user, frame++, 0.016, true);
    if (!cbs.on_key(cbs.user, 0x1b, true, 0, 0) || !cbs.on_key(cbs.user, 0x1b, false, 0, 0)) {
        fprintf(stderr, "preview passed Escape to the game\n");
        return 24;
    }
    mouse_buttons = 0;
    cbs.tick(cbs.user, frame++, 0.016, true);
    if (focus_held || cursor_visible) {
        fprintf(stderr, "preview retained mouse input after exit\n");
        return 23;
    }
    g_preview_action_cb(g_preview_action_user, g_preview_action_id);

    pthread_t ui_tid;
    if (pthread_create(&ui_tid, NULL, ui_config_thread, NULL) != 0) {
        fprintf(stderr, "pthread_create failed\n");
        return 16;
    }
    for (int i = 0; i < 300 && !atomic_load(&g_db_ready_ru); i++) {
        cbs.tick(cbs.user, frame++, 0.016, true);
        cbs.overlay(cbs.user, &ov);
        usleep(10000);
    }
    pthread_join(ui_tid, NULL);
    if (!atomic_load(&g_db_ready_ru)) {
        fprintf(stderr, "timed out waiting for live DB reload to lang=ru\n");
        return 17;
    }

    FILE *rf = fopen(ready_file, "wb");
    if (!rf) {
        fprintf(stderr, "failed to create ready_file\n");
        return 18;
    }
    fputs("READY\n", rf);
    fclose(rf);

    for (int i = 0; i < 12000; i++) {
        if (access(continue_file, F_OK) == 0) {
            break;
        }
        cbs.tick(cbs.user, frame++, 0.016, true);
        usleep(10000);
    }
    if (access(continue_file, F_OK) != 0) {
        fprintf(stderr, "timed out waiting for live update completion signal\n");
        return 19;
    }
    if (atomic_load(&g_updater_failed)) {
        fprintf(stderr, "unexpected Updater: failed log entry\n");
        return 20;
    }

    cbs.shutdown(cbs.user);
    if (dlclose(handle) != 0) {
        fprintf(stderr, "dlclose failed: %s\n", dlerror());
        return 21;
    }
    printf("HOST_OK draws=%zu pixels=%zu ru_index=%d\n", draws, pixels, g_ru_index);
    return 0;
}
"""


def seed_mixed_case_db(db_dir: Path) -> None:
    specs = [
        (
            "music/tracks.sqlite",
            "CREATE TABLE tracks (n INTEGER PRIMARY KEY, id TEXT, title TEXT, duration REAL, info TEXT);"
            "INSERT INTO tracks VALUES (1, 'm1', 'Night Ferry', 10.0, '{}');",
        ),
        (
            "music/subtitles.zh-Hans.sqlite",
            "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);"
            "INSERT INTO subtitle_cue VALUES ('m1', 0.0, 3.0, 'Night Ferry', '夜渡', NULL);",
        ),
        (
            "radio/tracks.sqlite",
            "CREATE TABLE tracks (n INTEGER PRIMARY KEY, id TEXT, title TEXT, duration REAL, info TEXT);"
            "INSERT INTO tracks VALUES (1, 'r1', 'Vice FM', 10.0, '{}');",
        ),
        (
            "radio/subtitles.zh-Hans.sqlite",
            "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);"
            "INSERT INTO subtitle_cue VALUES ('r1', 0.0, 3.0, 'Good evening', '晚上好', 'DJ');",
        ),
        (
            "npc/tracks.sqlite",
            "CREATE TABLE tracks (n INTEGER PRIMARY KEY, id TEXT, title TEXT, duration REAL, info TEXT);"
            "INSERT INTO tracks VALUES (1, 'n1', 'Ped', 5.0, '{}');",
        ),
        (
            "npc/subtitles.zh-Hans.sqlite",
            "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);"
            "INSERT INTO subtitle_cue VALUES ('n1', 0.0, 2.0, 'Hey there', '你好', NULL);",
        ),
        (
            "languages/ru/radio.sqlite",
            "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);"
            "INSERT INTO subtitle_cue VALUES ('r1', 0.0, 3.0, 'Good evening', 'Добрый вечер', 'DJ');",
        ),
    ]
    for rel, sql in specs:
        p = db_dir / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        with closing(sqlite3.connect(p)) as conn, conn:
            conn.executescript(sql)
    (db_dir / "npc" / "conversations.json").write_text("{}", encoding="utf-8")


def build_next_release_archive(
    orig_archive: Path, out_dir: Path, new_version: str
) -> tuple[Path, Path, str]:
    out_dir.mkdir(parents=True, exist_ok=True)
    next_archive = out_dir / "LeonidaSub-linux-x64.tar.gz"
    new_so_sha = ""
    with (
        tarfile.open(orig_archive, "r:gz") as src_tar,
        next_archive.open("wb") as raw_out,
        gzip.GzipFile(filename="", mode="wb", fileobj=raw_out, mtime=0) as gz,
        tarfile.open(fileobj=gz, mode="w") as dst_tar,
    ):
        for member in src_tar.getmembers():
            extracted = src_tar.extractfile(member)
            if extracted is None:
                continue
            data = extracted.read()
            if member.name == PENGVIN_SO:
                # Append inert padding bytes after ELF sections so SHA-256 changes while remaining a valid ELF.
                data = data + f"\nLEONIDASUB_E2E_UPGRADE_{new_version}\n".encode("ascii")
                new_so_sha = hashlib.sha256(data).hexdigest()
            elif member.name == "pengvin/leonidasub/mod.toml":
                lines = []
                for line in data.decode("utf-8").splitlines():
                    if line.strip().startswith("version ="):
                        lines.append(f'version = "{new_version}"')
                    else:
                        lines.append(line)
                data = ("\n".join(lines) + "\n").encode("utf-8")
            info = tarfile.TarInfo(name=member.name)
            info.size = len(data)
            info.mode = member.mode
            info.mtime = 0
            dst_tar.addfile(info, io.BytesIO(data))
    if not new_so_sha:
        raise RuntimeError(f"Source archive missing {PENGVIN_SO}")
    archive_sha = hashlib.sha256(next_archive.read_bytes()).hexdigest()
    sums_path = out_dir / "SHA256SUMS.txt"
    sums_path.write_text(
        f"{archive_sha}  LeonidaSub-linux-x64.tar.gz\n", encoding="ascii", newline="\n"
    )
    return next_archive, sums_path, new_so_sha


def start_local_release_server(
    tag: str, archive_path: Path, sums_path: Path
) -> tuple[http.server.ThreadingHTTPServer, int]:
    archive_bytes = archive_path.read_bytes()
    sums_bytes = sums_path.read_bytes()

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, fmt, *args):
            pass

        def do_GET(self):
            port = self.server.server_port
            if self.path == "/latest":
                body = json.dumps(
                    {
                        "tag_name": tag,
                        "assets": [
                            {
                                "name": "LeonidaSub-linux-x64.tar.gz",
                                "browser_download_url": f"http://127.0.0.1:{port}/download/{tag}/LeonidaSub-linux-x64.tar.gz",
                            },
                            {
                                "name": "SHA256SUMS.txt",
                                "browser_download_url": f"http://127.0.0.1:{port}/download/{tag}/SHA256SUMS.txt",
                            },
                        ],
                    }
                ).encode("utf-8")
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
            elif self.path == f"/download/{tag}/LeonidaSub-linux-x64.tar.gz":
                self.send_response(200)
                self.send_header("Content-Type", "application/octet-stream")
                self.send_header("Content-Length", str(len(archive_bytes)))
                self.end_headers()
                self.wfile.write(archive_bytes)
            elif self.path == f"/download/{tag}/SHA256SUMS.txt":
                self.send_response(200)
                self.send_header("Content-Type", "text/plain")
                self.send_header("Content-Length", str(len(sums_bytes)))
                self.end_headers()
                self.wfile.write(sums_bytes)
            else:
                self.send_response(404)
                self.end_headers()

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, port


def verify_glibc(archive: Path, root: Path) -> None:
    readelf = shutil.which("readelf")
    if not readelf:
        raise RuntimeError("GNU readelf (binutils) is required to check Linux runtime compatibility")
    limit = ".".join(map(str, MAX_GLIBC))
    failures = []
    with tarfile.open(archive, "r:gz") as package:
        for name in ("leonidasub-pack", "leonidasub-setup", PENGVIN_SO):
            entries = [item for item in package.getmembers() if item.name == name]
            if len(entries) != 1 or not entries[0].isfile():
                raise RuntimeError(f"Expected one regular file for {name} in {archive.name}")
            binary = root / Path(name).name
            with package.extractfile(entries[0]) as source, binary.open("wb") as dest:
                shutil.copyfileobj(source, dest)
            result = subprocess.run(
                [readelf, "--wide", "--version-info", "--dyn-syms", str(binary)],
                env={**os.environ, "LC_ALL": "C"},
                capture_output=True,
                text=True,
            )
            if result.returncode != 0:
                raise RuntimeError(f"readelf failed for {name}: {result.stderr.strip()}")
            # Weak imports can still carry mandatory GLIBC version requirements.
            versions = re.findall(r"\bName:\s+GLIBC_(\d+(?:\.\d+)+)\b", result.stdout)
            if not versions:
                raise RuntimeError(f"No GLIBC version requirements found for {name}")
            highest = max(tuple(map(int, v.split("."))) for v in versions)
            version = ".".join(map(str, highest))
            if highest > MAX_GLIBC:
                symbols = re.findall(rf"\bUND\s+(\S+)@GLIBC_{re.escape(version)}\b", result.stdout)
                detail = f" ({', '.join(symbols)})" if symbols else ""
                failures.append(f"{name} requires GLIBC_{version}{detail}, maximum is GLIBC_{limit}")
            else:
                print(f"[PASS] {name}: GLIBC_{version} <= GLIBC_{limit}", flush=True)
    if failures:
        raise RuntimeError("\n".join(failures))


def run_e2e(archive: Path, sums: Path, install_sh: Path) -> None:
    if sys.platform != "linux":
        raise RuntimeError("verify_pengvin_linux_e2e.py must run on Linux (e.g. WSL2 ext4)")
    cc = shutil.which("cc") or shutil.which("gcc") or shutil.which("clang")
    if not cc:
        raise RuntimeError("C compiler (cc/gcc/clang) required to build ABI 1.8 host")

    with tempfile.TemporaryDirectory(prefix="leonidasub-pengvin-e2e-") as tmp:
        root = Path(tmp)
        verify_glibc(archive, root)
        home = root / "home"
        mods = root / "pengvin-mods"
        data_dir = root / "pengvin-data"
        dist_v1 = root / "dist-v1"
        dist_v1.mkdir(parents=True)
        shutil.copyfile(archive, dist_v1 / "LeonidaSub-linux-x64.tar.gz")
        shutil.copyfile(sums, dist_v1 / "SHA256SUMS.txt")
        (home / ".config" / "PengVIn").mkdir(parents=True)
        (home / ".config" / "PengVIn" / "config.toml").write_text(
            f'mods_folder = "{mods.as_posix()}"\n', encoding="utf-8"
        )
        (mods / ".pengvin").mkdir(parents=True)
        data_dir.mkdir(parents=True)

        # Pre-seed mixed-case <mods>/LeonidaSub/db with SPEC.md v1 languages/ru pack.
        seed_mixed_case_db(mods / "LeonidaSub" / "db")

        # Step A: dash install.sh --yes --mods-folder <mods> --no-police --json
        env = {
            **os.environ,
            "HOME": str(home),
            "LEONIDASUB_RELEASE_BASE_URL": f"file://{dist_v1.as_posix()}",
        }
        install_res = subprocess.run(
            [
                "/bin/sh",
                str(install_sh),
                "--yes",
                "--mods-folder",
                str(mods),
                "--no-police",
                "--json",
            ],
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        if install_res.returncode != 0:
            raise RuntimeError(
                f"install.sh failed ({install_res.returncode}):\nSTDOUT:\n{install_res.stdout}\nSTDERR:\n{install_res.stderr}"
            )
        install_json = json.loads(install_res.stdout)
        assert install_json.get("ok") is True, install_json

        mod_dir = mods / "leonidasub"
        so_path = mod_dir / "libleonidasub_pengvin.so"
        pack_path = mod_dir / "leonidasub-pack"
        mod_toml = mod_dir / "mod.toml"
        state_toml = mods / ".pengvin" / "state.toml"
        assert so_path.is_file() and (stat.S_IMODE(so_path.stat().st_mode) & 0o111), "so missing or not executable"
        assert pack_path.is_file() and (stat.S_IMODE(pack_path.stat().st_mode) & 0o111), "pack missing or not executable"
        assert mod_toml.is_file(), "mod.toml missing"
        assert state_toml.is_file() and "leonidasub = true" in state_toml.read_text("utf-8")
        # Enable in mod.toml as well to verify hot-update preserves enabled = true.
        mod_toml.write_text(
            mod_toml.read_text("utf-8").replace("enabled = false", "enabled = true"),
            encoding="utf-8",
        )
        # Ensure LeonidaSub.toml has NO db_dir set so case-sensitive LeonidaSub/db discovery is exercised.
        cfg_candidates = [folder / "LeonidaSub.toml" for folder in (data_dir, mod_dir, mods)]
        cfg_path = next((path for path in cfg_candidates if path.is_file()), cfg_candidates[0])
        if cfg_path.is_file():
            lines = [
                ln
                for ln in cfg_path.read_text("utf-8").splitlines()
                if not ln.strip().startswith("db_dir")
            ]
            cfg_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
        print("[PASS] Step A: dash install.sh deployed PengVIn layout cleanly", flush=True)

        # Step B: Compile and launch real ABI 1.8 C host that dlopens libleonidasub_pengvin.so.
        host_c = root / "pengvin_host.c"
        host_bin = root / "pengvin_host"
        host_c.write_text(C_HOST_SRC, encoding="utf-8")
        subprocess.run(
            [cc, "-O2", "-Wall", "-Wextra", str(host_c), "-o", str(host_bin), "-ldl", "-lpthread"],
            check=True,
        )

        ready_file = root / "host.ready"
        continue_file = root / "host.continue"
        host_env = {**env, "LEONIDASUB_DISABLE_AUTO_UPDATE": "1"}
        host_proc = subprocess.Popen(
            [str(host_bin), str(so_path), str(mod_dir), str(data_dir), str(ready_file), str(continue_file)],
            env=host_env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        try:
            deadline = time.monotonic() + 20.0
            while not ready_file.is_file():
                if host_proc.poll() is not None:
                    out, err = host_proc.communicate()
                    raise RuntimeError(
                        f"ABI 1.8 host exited early ({host_proc.returncode}):\nSTDOUT:\n{out}\nSTDERR:\n{err}"
                    )
                if time.monotonic() > deadline:
                    raise RuntimeError("Timed out waiting for ABI 1.8 host readiness")
                time.sleep(0.05)
            cfg = tomllib.loads(cfg_path.read_text("utf-8"))
            for key in ("offset_x", "offset_y"):
                assert abs(cfg["radio"][key] + 0.1) < 1e-5, cfg["radio"]
            print("[PASS] Step B: dlopen + case-sensitive DB load + RGBA render + drag save + concurrent ru reload", flush=True)

            # Step C: While libleonidasub_pengvin.so is STILL dlopen'd, run live leonidasub-pack update via loopback HTTP.
            next_archive, next_sums, expected_new_so_sha = build_next_release_archive(
                archive, root / "dist-v9", "9.9.9"
            )
            server, port = start_local_release_server("v9.9.9", next_archive, next_sums)
            try:
                upd_env = {
                    **env,
                    "LEONIDASUB_RELEASE_API_URL": f"http://127.0.0.1:{port}/latest",
                    "LEONIDASUB_RELEASE_BASE_URL": f"http://127.0.0.1:{port}/download",
                }
                upd = subprocess.run(
                    [str(pack_path), "update", str(mods), "--force", "--json"],
                    env=upd_env,
                    capture_output=True,
                    text=True,
                    check=False,
                )
                if upd.returncode != 0:
                    raise RuntimeError(
                        f"live update failed ({upd.returncode}):\nSTDOUT:\n{upd.stdout}\nSTDERR:\n{upd.stderr}"
                    )
                upd_json = json.loads(upd.stdout)
                assert upd_json.get("ok") is True and upd_json.get("status") == "updated", upd_json
                actual_so_sha = hashlib.sha256(so_path.read_bytes()).hexdigest()
                assert actual_so_sha == expected_new_so_sha, (actual_so_sha, expected_new_so_sha)
                assert (stat.S_IMODE(so_path.stat().st_mode) & 0o777) == 0o755
                assert (stat.S_IMODE(pack_path.stat().st_mode) & 0o777) == 0o755
                mod_toml_text = mod_toml.read_text("utf-8")
                assert "enabled = true" in mod_toml_text, mod_toml_text
                assert 'version = "9.9.9"' in mod_toml_text, mod_toml_text
                receipt = mods / "LeonidaSub.install.json"
                assert receipt.is_file(), "LeonidaSub.install.json missing after Linux update"
                receipt_data = json.loads(receipt.read_text("utf-8"))
                assert receipt_data.get("version") == "9.9.9", receipt_data
                assert tomllib.loads(cfg_path.read_text("utf-8"))["radio"] == cfg["radio"]

                # Immediate --auto run must throttle cleanly with pure JSON.
                throttled = subprocess.run(
                    [str(pack_path), "update", str(mods), "--auto", "--json"],
                    env=upd_env,
                    capture_output=True,
                    text=True,
                    check=False,
                )
                if throttled.returncode != 0:
                    raise RuntimeError(
                        f"throttled check failed ({throttled.returncode}):\nSTDOUT:\n{throttled.stdout}\nSTDERR:\n{throttled.stderr}"
                    )
                thr_json = json.loads(throttled.stdout)
                assert thr_json.get("ok") is True and thr_json.get("status") == "throttled", thr_json
                print("[PASS] Step C: live dlopen hot-swap update (v9.9.9) + throttle JSON verified", flush=True)
            finally:
                server.shutdown()
                server.server_close()

            continue_file.write_text("GO\n", encoding="utf-8")
            out, err = host_proc.communicate(timeout=20)
            if host_proc.returncode != 0:
                raise RuntimeError(
                    f"ABI 1.8 host failed on shutdown ({host_proc.returncode}):\nSTDOUT:\n{out}\nSTDERR:\n{err}"
                )
            print(f"[PASS] Step D: clean on_shutdown + dlclose ({out.strip()})", flush=True)
        finally:
            if host_proc.poll() is None:
                host_proc.kill()
                host_proc.wait()


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Real Linux ext4 PengVIn ABI 1.8 dlopen + live hot-swap E2E verification."
    )
    parser.add_argument("--archive", required=True, type=Path, help="Path to LeonidaSub-linux-x64.tar.gz")
    parser.add_argument("--sums", required=True, type=Path, help="Path to SHA256SUMS.txt")
    parser.add_argument(
        "--install-sh",
        type=Path,
        default=ROOT / "install.sh",
        help="Path to install.sh (defaults to repo root install.sh)",
    )
    args = parser.parse_args()
    run_e2e(
        args.archive.resolve(strict=True),
        args.sums.resolve(strict=True),
        args.install_sh.resolve(strict=True),
    )


if __name__ == "__main__":
    main()
