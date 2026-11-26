import { installTextEncoding } from './utils/text-encoding.js'

// The generated bindings create TextEncoder/TextDecoder when the module is first loaded,
// so install the polyfill before any page imports pkg/.
installTextEncoding()

App({})
