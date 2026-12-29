/** What differs between the systems that the app runs on. */
export const IS_WINDOWS = navigator.userAgent.includes("Windows");

/** What people call the program that shows their files. */
export const FILES = IS_WINDOWS ? "Explorer" : "the file manager";
