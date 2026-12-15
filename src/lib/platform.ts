/** Whether Gatecrasher runs on a Mac, where the window has the Mac's own buttons and ⌘ replaces Ctrl. */
export const isMac = typeof navigator !== "undefined" && /Mac/.test(navigator.userAgent);

/** How the game program is named to the person: an app on a Mac, XCom2.exe elsewhere. */
export const gameProgram = isMac ? "the XCOM 2 app" : "XCom2.exe";
