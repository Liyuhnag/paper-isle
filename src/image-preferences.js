// Non-secret configuration shared by the editor and its desktop host.
export const providers = [
  { id: 's3', name: 'S3 兼容', region: 'us-east-1', endpoint: 'https://s3.us-east-1.amazonaws.com' },
  { id: 'minio', name: 'MinIO', region: 'us-east-1', endpoint: 'https://minio.example.com' },
  { id: 'r2', name: 'Cloudflare R2', endpoint: 'https://<账户 ID>.r2.cloudflarestorage.com' },
  { id: 'oss', name: '阿里云 OSS', region: 'oss-cn-hangzhou' },
  { id: 'cos', name: '腾讯云 COS', region: 'ap-guangzhou' },
  { id: 'kodo', name: '七牛云 Kodo' },
]
export const defaults = {
  mode: 'local',
  folder: 'images',
  provider: 's3',
  bucket: '',
  region: '',
  endpoint: '',
  prefix: 'images',
  base: '',
}
export const providerFor = (id) => providers.find((p) => p.id === id)
const segment = /^[\p{L}\p{M}\d_][\p{L}\p{M}\d_ .-]*$/u
export function folderPath(text) {
  const path = text.trim().replace(/\/+$/, '')
  if (!path || path.split('/').some((s) => !segment.test(s) || /[. ]$/.test(s) || s === 'node_modules'))
    throw Error('请填写项目内的相对目录，例如 assets/images。')
  return path
}
function origin(value, label) {
  try {
    const url = new URL(value)
    if (
      url.protocol !== 'https:' ||
      url.username ||
      url.password ||
      url.search ||
      url.hash ||
      /[()<>\s]/.test(value)
    )
      throw Error()
    return url.href.replace(/\/+$/, '')
  } catch {
    throw Error('请填写有效的 ' + label + '，以 https:// 开头。')
  }
}

// Read-only checks need the bucket's API endpoint, not a CDN or local destination.
export function validateConnection(input) {
  const provider = providerFor(input.provider)
  if (!provider || input.mode !== 'cloud') throw Error('请选择存储方式。')
  const bucket = input.bucket.trim()
  const region = provider.region ? input.region.trim() : ''
  if (!/^[A-Za-z0-9][\w.-]*$/.test(bucket) || bucket.includes('..')) throw Error('请填写有效的存储桶名称。')
  if (provider.id === 'cos' && !/-\d+$/.test(bucket)) throw Error('腾讯云存储桶名称须包含 APPID。')
  if (provider.region && !/^[a-z\d-]+$/i.test(region)) throw Error('请填写存储桶所在的地域。')
  const endpoint = provider.endpoint ? origin(input.endpoint.trim(), '服务端点') : ''
  return { mode: 'cloud', provider: provider.id, bucket, region, endpoint }
}

export function validateStorage(input) {
  const folder = folderPath(input.folder)
  if (input.mode === 'local') return { ...defaults, folder }
  const connection = validateConnection(input)
  const base = origin(input.base.trim(), '访问域名')
  const prefix = input.prefix.trim() ? folderPath(input.prefix) : ''
  return { ...connection, folder, base, prefix }
}
export const objectURL = (config, key) => config.base + '/' + key.split('/').map(encodeURIComponent).join('/')
