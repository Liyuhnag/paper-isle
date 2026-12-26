import { createHash } from 'node:crypto'
import { imageType } from '../src/project-images.js'
import { defaults, validateConnection, validateStorage, objectURL } from '../src/image-preferences.js'

const systemEntry = async (root) => {
  const { AsyncEntry } = await import('@napi-rs/keyring')
  const account = createHash('sha256').update(root).digest('hex')
  return new AsyncEntry('PaperIsle.ImageStorage', account)
}

// The webview only receives the public settings. Do not reuse credentials
// against a changed endpoint or a different provider.
function resolveKeys(settings, credentials, current) {
  if (settings.mode !== 'cloud') return
  if (credentials?.access?.trim() && credentials?.secret?.trim()) {
    return { access: credentials.access.trim(), secret: credentials.secret.trim() }
  }
  if (
    !credentials &&
    settings.provider === current?.settings.provider &&
    settings.endpoint === current.settings.endpoint
  )
    return current.keys
}

function connectionFailure(error) {
  const status = Number(error?.statusCode || error?.status || error?.resp?.statusCode)
  if ([401, 403].includes(status)) return 'denied'
  if ([404, 631].includes(status)) return 'missing'
  if ([301, 307, 400].includes(status)) return 'endpoint'
  if (
    [408, 504].includes(status) ||
    ['ETIMEDOUT', 'ESOCKETTIMEDOUT'].includes(error?.code) ||
    error?.name === 'TimeoutError'
  )
    return 'timeout'
  return 'unreachable'
}

export function createStorage({ entry = systemEntry, put = putObject, probe = checkBucket } = {}) {
  const profiles = new Map()
  return {
    async open(root) {
      if (!profiles.has(root)) {
        const value = await (await entry(root)).getPassword()
        const profile = value && JSON.parse(value)
        profiles.set(
          root,
          profile
            ? { settings: validateStorage(profile.settings), keys: profile.keys }
            : { settings: defaults },
        )
      }
      return profiles.get(root).settings
    },
    async test(root, input, credentials) {
      const settings = validateConnection(input)
      const keys = resolveKeys(settings, credentials, profiles.get(root))
      if (!keys) return { ok: false, code: 'credentials' }
      // Kodo and other SDKs may retry internally. Bound the time the UI waits
      // and return only stable codes, never the service's signed request data.
      let timer
      try {
        const limit = new Promise((_, reject) => {
          timer = setTimeout(() => reject(new DOMException('timeout', 'TimeoutError')), 10000)
        })
        await Promise.race([probe(settings, keys), limit])
        return { ok: true }
      } catch (error) {
        return { ok: false, code: connectionFailure(error) }
      } finally {
        clearTimeout(timer)
      }
    },
    async save(root, input, credentials) {
      const settings = validateStorage(input)
      const keys = resolveKeys(settings, credentials, profiles.get(root))
      if (settings.mode === 'cloud' && !keys) throw Error('请配置当前服务的密钥')
      const profile = { settings, keys }
      await (await entry(root)).setPassword(JSON.stringify(profile))
      profiles.set(root, profile)
      return settings
    },
    snapshot(root) {
      const { settings, keys } = profiles.get(root) || { settings: defaults }
      return {
        folder: settings.folder,
        async upload(name, bytes) {
          if (settings.mode !== 'cloud') return {}
          const key = [settings.prefix, name].filter(Boolean).join('/')
          try {
            await put(settings, keys, key, Buffer.from(bytes), imageType(name))
            return { url: objectURL(settings, key) }
          } catch {
            // Provider errors can contain request metadata. Only expose the fallback.
            return { uploadFailed: true }
          }
        },
      }
    },
  }
}

async function clientFor({ provider, bucket, region }, { access, secret }, timeout) {
  if (provider === 'oss') {
    const { default: OSS } = await import('ali-oss')
    return new OSS({ accessKeyId: access, accessKeySecret: secret, bucket, region, secure: true, timeout })
  }
  if (provider === 'cos') {
    const { default: COS } = await import('cos-nodejs-sdk-v5')
    return new COS({ SecretId: access, SecretKey: secret, Protocol: 'https:', Timeout: timeout })
  }
  if (provider === 'kodo') {
    const { default: qiniu } = await import('qiniu')
    return {
      qiniu,
      mac: new qiniu.auth.digest.Mac(access, secret),
      options: new qiniu.conf.Config({ useHttpsDomain: true }),
    }
  }
  if (['s3', 'r2', 'minio'].includes(provider)) {
    const { AwsClient } = await import('aws4fetch')
    return new AwsClient({
      accessKeyId: access,
      secretAccessKey: secret,
      service: 's3',
      region: region || 'auto',
      retries: 0,
    })
  }
  throw Error('未支持的存储类型')
}

// Only request bucket metadata. Do not enumerate, download or write objects.
export async function checkBucket(config, keys) {
  const { provider, bucket, region, endpoint } = config
  const client = await clientFor(config, keys, 10000)
  if (provider === 'oss') {
    await client.getBucketInfo(bucket)
  } else if (provider === 'cos') {
    await client.headBucket({ Bucket: bucket, Region: region })
  } else if (provider === 'kodo') {
    const { qiniu, mac, options } = client
    const result = await new qiniu.rs.BucketManager(mac, options).getBucketInfo(bucket)
    if (!result.ok()) throw result.resp
  } else {
    const response = await client.fetch(endpoint + '/' + bucket, {
      method: 'HEAD',
      redirect: 'error',
      signal: AbortSignal.timeout(10000),
    })
    if (!response.ok) throw response
  }
}

export async function putObject(config, keys, key, body, mime) {
  const { provider, bucket, region, endpoint } = config
  const client = await clientFor(config, keys, 30000)
  if (provider === 'oss') {
    await client.put(key, body, { mime, headers: { 'x-oss-forbid-overwrite': 'true' } })
  } else if (provider === 'cos') {
    await client.putObject({ Bucket: bucket, Region: region, Key: key, Body: body, ContentType: mime })
  } else if (provider === 'kodo') {
    const { qiniu, mac, options } = client
    const policy = new qiniu.rs.PutPolicy({ scope: bucket + ':' + key, insertOnly: 1 })
    const uploader = new qiniu.form_up.FormUploader(options)
    const extra = new qiniu.form_up.PutExtra()
    extra.mimeType = mime
    const response = await uploader.put(policy.uploadToken(mac), key, body, extra)
    if (!response.ok()) throw Error('上传失败')
  } else {
    const url = endpoint + '/' + bucket + '/' + key.split('/').map(encodeURIComponent).join('/')
    const response = await client.fetch(url, {
      method: 'PUT',
      body,
      redirect: 'error',
      signal: AbortSignal.timeout(30000),
      headers: { 'Content-Type': mime, 'If-None-Match': '*' },
    })
    if (!response.ok) throw Error('上传失败')
  }
}
