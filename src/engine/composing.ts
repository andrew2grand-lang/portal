/**
 * This key belongs to the input method (Japanese, Chinese and others): it picks or drops what's being composed, and isn't
 * meant for Ithmo. The Mac's web engine sends the Esc that ends composing afterwards, when `isComposing` is false again:
 * only the old key code still tells.
 */
export const composing = (e: { isComposing: boolean; keyCode: number }) => e.isComposing || e.keyCode === 229
