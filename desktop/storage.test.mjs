import { test } from 'node:test'
import assert from 'node:assert/strict'
import OSS from 'ali-oss'
import COS from 'cos-nodejs-sdk-v5'
import qiniu from 'qiniu'
import { createStorage, putObject } from './object-storage.mjs'
import { defaults, providers, validateStorage } from '../src/image-preferences.js'
const keys = { access: 'test-only', secret: 'no-real-secret' }
const body = Buffer.from([11, 32, 88])
const config = (p) =>
  validateStorage({
    ...defaults,
    mode: 'cloud',
    provider: p.id,
    region: p.region || '',
    endpoint: 'https://storage.example.com',
    bucket: 'demo-1250000000',
    base: 'https://cdn.example.com/',
  })
for (const p of providers) {
  test('Routes ' + p.name + ' through the expected client and key', async (t) => {
    const settings = config(p)
    const key = 'images/海边.png'
    let calls = 0
    t.mock.method(globalThis, 'fetch', async (request) => {
      calls++
      assert(['s3', 'r2', 'minio'].includes(p.id))
      assert.equal(request.method, 'PUT')
      assert.equal(decodeURIComponent(request.url), 'https://storage.example.com/demo-1250000000/' + key)
      assert(request.headers.has('authorization'))
      assert.deepEqual(Buffer.from(await request.arrayBuffer()), body)
      return new Response('', { status: 200 })
    })
    t.mock.method(OSS.prototype, 'put', async (name, bytes) => {
      calls++
      assert.equal(p.id, 'oss')
      assert.equal(name, key)
      assert.deepEqual(bytes, body)
    })
    t.mock.method(COS.prototype, 'putObject', async (options) => {
      calls++
      assert.equal(p.id, 'cos')
      assert.equal(options.Key, key)
      assert.equal(options.Region, settings.region)
      assert.deepEqual(options.Body, body)
    })
    t.mock.method(qiniu.form_up.FormUploader.prototype, 'put', async (token, name, bytes) => {
      calls++
      assert.equal(p.id, 'kodo')
      assert(token)
      assert.equal(name, key)
      assert.deepEqual(bytes, body)
      return { ok: () => true }
    })
    await putObject(settings, keys, key, body, 'image/png')
    assert.equal(calls, 1)
  })
}
test('Per-project vault, explicit credentials, offline fallback and path validation', async () => {
  const vault = new Map()
  const entry = async (root) => ({
    getPassword: () => vault.get(root),
    setPassword: (value) => vault.set(root, value),
  })
  const input = config(providers[0])
  const storage = createStorage({ entry, put: async () => {} })
  await storage.open('a')
  await storage.save('a', input, keys)
  const loaded = createStorage({
    entry,
    put: async () => {
      throw Error('unavailable')
    },
  })
  assert.deepEqual(await loaded.open('a'), input)
  assert.deepEqual(await loaded.open('b'), defaults)
  assert(!JSON.stringify(await loaded.open('a')).includes(keys.secret))
  await assert.rejects(loaded.save('a', { ...input, endpoint: 'https://elsewhere.example.com' }))
  assert.deepEqual(await loaded.snapshot('a').upload('image.png', body), { uploadFailed: true })
  assert.deepEqual(await storage.snapshot('a').upload('image.png', body), {
    url: 'https://cdn.example.com/images/image.png',
  })
  for (const folder of [
    '../outside',
    'hidden/../../tmp',
    '/absolute',
    'x//x',
    'C:\\path',
    '.git',
    'node_modules',
  ]) {
    assert.throws(() => validateStorage({ ...defaults, folder }))
  }
})

for (const p of providers) {
  test('Read-only connection check for ' + p.name, async (t) => {
    const settings = config(p)
    const calls = []
    t.mock.method(globalThis, 'fetch', async (request) => {
      calls.push('s3')
      assert.equal(request.method, 'HEAD')
      assert.equal(request.url, settings.endpoint + '/' + settings.bucket)
      assert(request.headers.has('authorization'))
      assert.equal(request.body, null)
      return new Response(null, { status: 200 })
    })
    t.mock.method(OSS.prototype, 'getBucketInfo', async (bucket) => {
      calls.push('oss')
      assert.equal(bucket, settings.bucket)
    })
    t.mock.method(COS.prototype, 'headBucket', async (params) => {
      calls.push('cos')
      assert.deepEqual(params, { Bucket: settings.bucket, Region: settings.region })
    })
    t.mock.method(qiniu.rs.BucketManager.prototype, 'getBucketInfo', async (bucket) => {
      calls.push('kodo')
      assert.equal(bucket, settings.bucket)
      return { ok: () => true }
    })
    const storage = createStorage({
      entry: () => assert.fail('Saving a connection test'),
      put: () => assert.fail('Uploaded an object'),
    })
    assert.deepEqual(await storage.test('a', { ...settings, base: '', folder: '' }, keys), { ok: true })
    assert.deepEqual(calls, [p.endpoint ? 's3' : p.id])
  })
}

test('Testing drafts does not switch storage, save credentials, or upload files', async () => {
  const vault = new Map()
  const entry = async (root) => ({
    getPassword: () => vault.get(root),
    setPassword: (value) => vault.set(root, value),
  })
  const seen = [],
    uploads = []
  const storage = createStorage({
    entry,
    probe: async (s, k) => {
      seen.push([s.bucket, k.access])
      if (s.bucket === 'forbidden') throw Object.assign(Error(k.secret), { statusCode: 403 })
      if (s.bucket === 'slow') throw Object.assign(Error(k.secret), { code: 'ETIMEDOUT' })
      if (s.bucket === 'notfound') throw Object.assign(Error(k.secret), { status: 404 })
    },
    put: async (s) => uploads.push(s.provider),
  })
  const first = config(providers[0])
  const second = { ...config(providers[3]), base: 'https://second.example.com' }
  await storage.save('a', first, keys)
  const original = vault.get('a')
  assert.deepEqual(await storage.test('a', first), { ok: true })
  for (const [bucket, code] of [
    ['forbidden', 'denied'],
    ['slow', 'timeout'],
    ['notfound', 'missing'],
  ]) {
    assert.deepEqual(await storage.test('a', { ...first, bucket }), { ok: false, code })
  }
  for (const input of [second, { ...first, endpoint: 'https://new.example.com' }]) {
    assert.deepEqual(await storage.test('a', input), { ok: false, code: 'credentials' })
  }
  assert.deepEqual(await storage.test('b', first), { ok: false, code: 'credentials' })
  assert.deepEqual(await storage.test('a', second, { access: 'other', secret: 'test' }), { ok: true })
  assert.equal(seen.length, 5)
  assert.deepEqual(seen.at(-1), [second.bucket, 'other'])
  assert.equal(vault.get('a'), original)
  assert.deepEqual(await storage.open('a'), first)
  const inFlight = storage.snapshot('a')
  await storage.save('a', second, keys)
  await storage.open('a')
  assert.deepEqual(uploads, [])
  assert.equal((await inFlight.upload('first.png', body)).url, 'https://cdn.example.com/images/first.png')
  assert.equal(
    (await storage.snapshot('a').upload('new.png', body)).url,
    'https://second.example.com/images/new.png',
  )
  assert.deepEqual(uploads, ['s3', 'oss'])
})
