#!/usr/bin/env node

const { spawnSync } = require('node:child_process')

const rawArgs = process.argv.slice(2)
const args = ['build', '--platform', ...rawArgs]

const hasFeatureArg = rawArgs.some(
  (arg) => arg === '--features' || arg === '-F' || arg.startsWith('--features='),
)

if (!hasFeatureArg) {
  const target = readOption(rawArgs, '--target') || readOption(rawArgs, '-t')
  const isWindowsTarget = target ? target.includes('windows') : process.platform === 'win32'
  args.push('--features', isWindowsTarget ? 'cable,win10' : 'cable')
}

const command = process.platform === 'win32' ? 'napi.cmd' : 'napi'
const result = spawnSync(command, args, {
  stdio: 'inherit',
  shell: process.platform === 'win32',
})

if (result.error) {
  console.error(result.error)
  process.exit(1)
}

process.exit(result.status || 0)

function readOption(args, name) {
  const inline = args.find((arg) => arg.startsWith(`${name}=`))
  if (inline) {
    return inline.slice(name.length + 1)
  }

  const index = args.indexOf(name)
  return index === -1 ? null : args[index + 1] || null
}
