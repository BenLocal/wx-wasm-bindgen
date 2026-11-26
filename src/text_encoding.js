// Injected by wx-wasm-bindgen: WeChat Mini Programs lack TextEncoder/TextDecoder,
// so fall back to a minimal UTF-8 implementation when they are missing.
const WXTextEncoder = typeof TextEncoder !== 'undefined' ? TextEncoder : class {
    get encoding() {
        return 'utf-8';
    }

    encode(str = '') {
        const out = [];
        for (let i = 0; i < str.length; i++) {
            let cp = str.charCodeAt(i);
            if (cp >= 0xd800 && cp <= 0xdbff && i + 1 < str.length) {
                const next = str.charCodeAt(i + 1);
                if (next >= 0xdc00 && next <= 0xdfff) {
                    cp = 0x10000 + ((cp - 0xd800) << 10) + (next - 0xdc00);
                    i++;
                }
            }
            if (cp >= 0xd800 && cp <= 0xdfff) {
                cp = 0xfffd;
            }
            if (cp < 0x80) {
                out.push(cp);
            } else if (cp < 0x800) {
                out.push(0xc0 | (cp >> 6), 0x80 | (cp & 0x3f));
            } else if (cp < 0x10000) {
                out.push(0xe0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
            } else {
                out.push(0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3f), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
            }
        }
        return new Uint8Array(out);
    }
};

const WXTextDecoder = typeof TextDecoder !== 'undefined' ? TextDecoder : class {
    get encoding() {
        return 'utf-8';
    }

    decode(input) {
        if (input === undefined) {
            return '';
        }
        const bytes = input instanceof Uint8Array ? input : new Uint8Array(input.buffer || input);
        let out = '';
        let i = 0;
        while (i < bytes.length) {
            const b = bytes[i++];
            let cp;
            if (b < 0x80) {
                cp = b;
            } else if (b >= 0xc0 && b < 0xe0) {
                cp = ((b & 0x1f) << 6) | (bytes[i++] & 0x3f);
            } else if (b >= 0xe0 && b < 0xf0) {
                cp = ((b & 0x0f) << 12) | ((bytes[i++] & 0x3f) << 6) | (bytes[i++] & 0x3f);
            } else if (b >= 0xf0) {
                cp = ((b & 0x07) << 18) | ((bytes[i++] & 0x3f) << 12) | ((bytes[i++] & 0x3f) << 6) | (bytes[i++] & 0x3f);
            } else {
                cp = 0xfffd;
            }
            out += String.fromCodePoint(cp);
        }
        return out;
    }
};

