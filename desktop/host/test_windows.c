// Standalone Win32 adapter check on a hidden, process-local test window.
#include "windows.c"
#include <assert.h>
#include <shlobj.h>

static HWND test_window;
void *blood_win_hwnd_for_host(uint64_t host) {
    return host == 42 ? test_window : NULL;
}

int main(void) {
    test_window = CreateWindowExW(0, L"STATIC", L"", WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT, CW_USEDEFAULT, 640, 480, NULL, NULL, GetModuleHandle(NULL), NULL);
    assert(test_window != NULL);
    assert(!measure_ui_attach(0) && measure_ui_attach(42));
    const WCHAR names[] = L"C:\\Trasa A.csv\0C:\\\u00DAzemie.sqc\0";
    HGLOBAL data = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, sizeof(DROPFILES) + sizeof(names));
    DROPFILES *drop = GlobalLock(data);
    assert(drop);
    drop->pFiles = sizeof(*drop);
    drop->pt.x = 40;
    drop->pt.y = 80;
    drop->fWide = TRUE;
    memcpy(drop + 1, names, sizeof(names));
    GlobalUnlock(data);
    SendMessageW(test_window, WM_DROPFILES, (WPARAM)data, 0);
    const char expected[] = "C:\\Trasa A.csv\0C:\\\xC3\x9Azemie.sqc";
    uint8_t bytes[sizeof(expected)];
    float x = 0, y = 0;
    assert(measure_ui_paths(42, &x, &y, NULL, 0) == sizeof(expected));
    assert(measure_ui_paths(42, &x, &y, bytes, sizeof(bytes)) == sizeof(expected));
    assert(x > 0 && x * 2 == y && !memcmp(bytes, expected, sizeof(expected)));
    assert(measure_ui_paths(42, &x, &y, NULL, 0) == 0);
    assert(!measure_ui_open_pdf((const uint8_t *)"https://a.org/a.pdf",19));
    assert(!measure_ui_open_pdf((const uint8_t *)"C:\\test.exe",11));
    DestroyWindow(test_window);
    measure_ui_clear();
    return 0;
}
