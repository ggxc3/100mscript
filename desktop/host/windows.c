#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#endif
#define UNICODE 1
#define _UNICODE 1
#include <windows.h>
#include <commctrl.h>
#include <shellapi.h>
#include "paths.h"

extern void *blood_win_hwnd_for_host(uint64_t host);

static void receive_paths(HWND window, uint64_t host, HDROP files) {
    POINT pt;
    if (!DragQueryPoint(files, &pt)) return;
    UINT count = DragQueryFileW(files, 0xFFFFFFFF, NULL, 0);
    if (!count || count > 65536) return;
    UINT longest = 0;
    for (UINT i = 0; i < count; ++i) {
        UINT wide = DragQueryFileW(files, i, NULL, 0);
        if (!wide || wide > 32767) return;
        if (wide > longest) longest = wide;
    }
    WCHAR *name = calloc((size_t)longest + 1, sizeof(*name));
    if (!name) return;
    float scale = (float)GetDpiForWindow(window) / 96.0f;
    if (scale <= 0.0f) scale = 1.0f;
    PathDrop *d = NULL;
    size_t size = 0;
    for (int pass = 0; pass <= 1; ++pass) {
        size = 0;
        for (UINT i = 0; i < count; ++i) {
            if (!DragQueryFileW(files, i, name, longest + 1)) goto done;
            int n = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, name, -1,
                  d ? (char *)d->bytes + size : NULL, d ? (int)(d->size - size) : 0, NULL, NULL);
            if (n <= 0 || (size_t)n > (d ? d->size : MAX_PATH_BYTES) - size) goto done;
            size += (size_t)n;
        }
        if (!pass) {
            d = paths_new(host, (float)pt.x / scale, (float)pt.y / scale, size);
            if (!d) goto done;
        }
    }
    if (d && d->size == size) { paths_send(d); d = NULL; }
done:
    free(name);
    free(d);
}
static LRESULT CALLBACK drop_proc(HWND window, UINT msg, WPARAM w, LPARAM l, UINT_PTR id, DWORD_PTR data) {
    if (msg == WM_DROPFILES) {
        receive_paths(window, (uint64_t)data, (HDROP)w);
        DragFinish((HDROP)w);
        return 0;
    }
    if (msg == WM_NCDESTROY) RemoveWindowSubclass(window, drop_proc, id);
    return DefSubclassProc(window, msg, w, l);
}
int32_t measure_ui_attach(uint64_t host) {
    HWND window = (HWND)blood_win_hwnd_for_host(host);
    if (!window || !SetWindowSubclass(window, drop_proc, 1, (DWORD_PTR)host)) return 0;
    DragAcceptFiles(window, TRUE);
    return 1;
}
int32_t measure_ui_open_pdf(const uint8_t *data, uint64_t n) {
    if (!n || n > MAX_PATH_BYTES || memchr(data, 0, n)) return 0;
    int count = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, (const char *)data, (int)n, NULL, 0);
    if (count < 7 || count > 32767) return 0;
    WCHAR *path = calloc((size_t)count + 1, sizeof(*path));
    if (!path) return 0;
    int32_t ok = 0;
    if (MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, (const char *)data, (int)n, path, count) == count &&
        (path[1] == L':' && (path[2] == L'\\' || path[2] == L'/')) &&
        !_wcsicmp(path + count - 4, L".pdf")) {
        ok = (INT_PTR)ShellExecuteW(NULL, L"open", path, NULL, NULL, SW_SHOWNORMAL) > 32;
    }
    free(path);
    return ok;
}
