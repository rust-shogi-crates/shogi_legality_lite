// Project Charon's structured LLBC onto the recursive calls of prelegality.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

const { fun_decls: functions, files } = JSON.parse(readFileSync(process.argv[2])).translated
const source = readFileSync('shogi_legality_lite/src/prelegality.rs', 'utf8')
const lines = source.split('\n')
const name = f => f?.item_meta.name.Untagged.elem.Ident?.[0]
const targets = ['is_mate', 'all_valid_moves', 'is_valid']
const core = readFileSync('Cargo.lock', 'utf8').split('[[package]]')
  .filter(block => block.includes('name = "shogi_core"'))
assert.equal(core.length, 1)
assert.ok(core[0].includes('checksum = "3d0a7de4ff7c66bf0b6346bda1d530c94a496f8aa3317938923886c58191aa14"'),
  'Review shogi_core move and iterator semantics before updating the checksum')

// Guards and iterator semantics are reviewed assumptions. Reject edits to
// those bodies until reviewed, but leave the recursive argument to the proof.
const reviewed = {
  is_mate: '04d0f4ac33e2f0b9854603f58b66b101b3f69081df94d312d8e7bcb34c770feb',
  all_valid_moves: 'e0713c256248b3057ab93e3518321ca987e5d496b9619981cc3723958f76e01b',
  is_valid: '9c1d656c123c9df12605ce9688a911d600969134dcdde78b4d4df3555d18dc6d',
}
for (const target of targets) {
  const matches = functions.filter(f => name(f) === target && f.body.Structured)
  assert.equal(matches.length, 1, target)
  const { file_id, beg, end } = matches[0].body.Structured.span.Untagged.data
  assert.equal(files[file_id].contents, source, 'LLBC does not match prelegality.rs')
  let body = lines.slice(beg.line - 1, end.line).join('\n')
  if (target === 'is_valid') {
    body = body.replace(/if is_mate\((&next|position)\)/, 'if is_mate(ARG)')
  }
  const digest = createHash('sha256').update(body).digest('hex')
  assert.equal(digest, reviewed[target], 'Review control flow and assumptions for ' + target)
}

function root(place) {
  while (place.kind.Projection) place = place.kind.Projection[0]
  return place.kind.Local
}

const edges = new Set()
let filterChecked = false
function visit(node, caller, aliases = new Map([[1, 1], [2, 2]])) {
  if (!node || typeof node !== 'object') return
  if (!node.statements) {
    for (const child of Object.values(node)) visit(child, caller, aliases)
    return
  }
  // Branches inherit definitions from their enclosing block.
  const env = new Map(aliases)
  const resolve = place => env.get(root(place))
  const operand = arg => resolve(arg.Move ?? arg.Copy?.[0] ?? {kind: {}})
  for (const {kind} of node.statements) {
    if (kind.Assign) {
      const [dst, rhs] = kind.Assign
      const value = rhs.Ref ? resolve(rhs.Ref.place)
        : rhs.Use ? operand(rhs.Use[0])
        : rhs.Aggregate?.[1].length === 1 ? operand(rhs.Aggregate[1][0]) : undefined
      env.set(root(dst), value)
    } else if (kind.Call) {
      const {call, dest} = kind.Call
      const callee = name(functions[call.func.Regular?.kind.Fun])
      const args = call.args.map(operand)
      env.delete(root(dest))
      if (caller === 'is_valid' && callee === 'clone' && args[0] === 1) {
        env.set(root(dest), 'clone')
      }
      if (caller === 'is_valid' && callee === 'make_move') {
        assert.deepEqual(args, ['clone', 2])
        for (const [id, value] of env) if (value === 'clone') env.set(id, 'afterDrop')
      }
      if (caller === 'all_valid_moves' && callee === 'filter') {
        assert.equal(args[1], 1, 'filter must capture the input position')
        filterChecked = true
      }
      if (!targets.includes(callee)) continue
      const from = caller === 'call_mut' ? 'all_valid_moves' : caller
      assert.ok(targets.includes(from), 'unexpected caller: ' + from)
      assert.equal(callee, targets[(targets.indexOf(from) + 1) % 3], 'unexpected recursion')
      const arg = args[0]
      assert.ok(arg === 1 || (from === 'is_valid' && arg === 'afterDrop'), 'unknown position argument')
      edges.add([from, callee, arg].join(' '))
    } else if (kind.Switch || kind.Loop) {
      visit(kind, caller, env)
    }
  }
}
for (const f of functions) {
  if (f?.body.Structured) visit(f.body.Structured.body, name(f))
}
assert.ok(filterChecked, 'missing iterator filter')
assert.equal(edges.size, 3, 'expected exactly three distinct recursive edges')
console.log(`-- Generated from Charon LLBC. See verification/README.md for assumptions.
inductive State where
  | is_mate (empty : Nat)
  | all_valid_moves (empty : Nat)
  | is_valid (empty : Nat)

-- Child first, as required by WellFounded.
inductive Calls : State → State → Prop where`)
for (const edge of [...edges].sort()) {
  const [from, to, arg] = edge.split(' ')
  const parent = from === 'is_valid' ? '(n + 1)' : 'n'
  const child = arg === 'afterDrop' ? 'n' : parent
  console.log(`  | from_${from} (n : Nat) : Calls (.${to} ${child}) (.${from} ${parent})`)
}
