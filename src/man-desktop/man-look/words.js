// MAN's words for the desktop in the user's language: JSON files of the package
// man-widgets (src/man-widgets/locales), English text → translation.
import GLib from 'gi://GLib';

const LOCALES = '/usr/share/man-widgets/locales';
let words = null;

export function t(text) {
    if (!words) {
        words = {};
        for (const name of GLib.get_language_names()) {
            const lang = name.split('.')[0];
            if (lang === 'C' || lang.startsWith('en'))
                break;
            try {
                words = JSON.parse(new TextDecoder().decode(GLib.file_get_contents(`${LOCALES}/${lang}.json`)[1]));
                break;
            } catch {
            }
        }
    }
    return words[text] ?? text;
}
