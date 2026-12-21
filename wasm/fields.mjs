// Compact rattle-wasm ABI. Each instance owns its input and output slots.
export async function createFields(wasmBytes) {
  const { instance } = await WebAssembly.instantiate(wasmBytes)
  const api = instance.exports
  const base = api.__input_base.value
  const second = base + 16
  const result = base + 32
  const view = new DataView(api.memory.buffer)
  const input = new Uint8Array(api.memory.buffer, base + 40)
  const encoder = new TextEncoder()

  function bytes(value) {
    if (typeof value === 'string') return encoder.encode(value)
    if (value instanceof Uint8Array) return value
    throw new TypeError('Expected a string or Uint8Array')
  }

  function put(slot, data, offset = 0) {
    input.set(data, offset)
    view.setBigUint64(slot, BigInt(input.byteOffset + offset), true)
    view.setBigUint64(slot + 8, BigInt(data.length), true)
  }

  function validId(value) {
    const id = bytes(value)
    if (id.length > 128) return false
    put(base, id)
    api['osc7501::valid_id'](result, base)
    return view.getUint8(result) === 1
  }

  // null represents the root. Explicit empty IDs are invalid.
  function inSubtree(id, parent) {
    const path = id === null ? new Uint8Array() : bytes(id)
    const prefix = parent === null ? new Uint8Array() : bytes(parent)
    if (id !== null && !validId(path)) return false
    if (parent !== null && !validId(prefix)) return false
    put(base, path)
    put(second, prefix, path.length)
    api['osc7501::in_subtree'](result, base, second)
    return view.getUint8(result) === 1
  }

  function progress(value) {
    const raw = bytes(value)
    if (raw.length > 4088) return null
    put(base, raw)
    api['osc7501::percent'](result, base)
    const n = view.getUint8(result)
    return n <= 100 ? n : null
  }

  return { validId, inSubtree, progress }
}
