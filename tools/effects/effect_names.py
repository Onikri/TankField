"""Which button of the game each damaging or healing effect belongs to: the table of the combat meter (F9).

  python tools/effects/effect_names.py DATA NAMES OUT
      DATA: folder with the game's own mods/*/gamedata XML (read from the installation); NAMES: the client's catalog of buttons and talents

Nothing is told by the names of the effects: from every ability, trait and talent of a hero the data's own references are followed (effect to effect,
behavior, missile, unit that is made, its weapon) and the nearest one that leads to an effect gives it its button.
OUT: lines "effect<TAB>hero<TAB>button": `*` for the hero's own weapon, hero empty for what belongs to everybody."""
import sys, re, json, collections, pathlib
import xml.etree.ElementTree as ET

# what every hero has on his card and is no ability of his
COMMON = {'Hearthstone', 'HearthstoneNoMana', 'AmazonWarTravelerSummonMount', 'Mount', 'Dismount', 'CaptureMacGuffin', 'CaptureMacGuffinTwo', 'LootSpray', 'LootYellVoiceLine', 'LootTaunt', 'LootDance', 'Taunt', 'Dance'}
WORDS = r'[A-Z]+(?![a-z])|[A-Z]?[a-z]+|[0-9]+'
KINDS = {'Effect', 'Behavior', 'Abil', 'Weapon', 'Unit', 'Talent', 'Hero', 'Button', 'Accumulator', 'Turret', 'Item', 'Validator'}
def kind_of(tag):
    for k in sorted(KINDS, key=len, reverse=True):
        if tag.startswith('C' + k): return k
# which catalogs a field may name, by the field's own word; everything else is looked for among the effects and behaviors
def kinds_for(field, owner):
    f = field.lower()
    if 'validator' in f or f in ('requirements', 'editorcategories', 'name', 'id', 'parent', 'model', 'sound', 'alert', 'kind', 'damagekind', 'marker', 'categories', 'impactlocation', 'launchlocation', 'whichunit'): return ()
    if 'remove' in f or 'cancel' in f or 'require' in f or 'exclude' in f: return ()
    if 'weapon' in f: return ('Weapon',)
    if 'turret' in f: return ('Turret',)
    if 'unit' in f: return ('Unit',)
    if 'abil' in f: return ('Abil',)
    if 'behavior' in f or 'buff' in f: return ('Behavior',)
    if 'effect' in f: return ('Effect',)
    return ('Effect', 'Behavior')

def main(data, names, out):
    catalog = json.load(open(names, encoding='utf-8'))
    named_in_game = {k.lower(): v['name'] for part in ('talents', 'buttons') for k, v in catalog[part].items() if re.search('[А-Яа-я]', v['name'] or '')}
    has_name = lambda button: button == '*' or button.lower() in named_in_game
    entries = {k: {} for k in KINDS}
    for path in sorted(pathlib.Path(data).rglob('*.xml')):
        try: root = ET.parse(path).getroot()
        except ET.ParseError as e: print('not read:', path.name, e); continue
        for e in root:
            k = kind_of(e.tag)
            if k and e.get('id'): entries[k].setdefault(e.get('id'), []).append(e)
    print({k: len(v) for k, v in entries.items()})
    # a field of an entry as (its name, the value, the element); the class's defaults are left out, parents are followed
    memo = {}
    def fields(kind, name, seen=()):
        key = (kind, name)
        if key in memo: return memo[key]
        got = []
        for e in entries[kind].get(name, ()):
            parent = e.get('parent')
            if parent and parent not in seen and parent != name: got += fields(kind, parent, seen + (name,))
            for x in e.iter():
                if x is e: continue
                if x.get('value'): got.append((x.tag, x.get('value').replace('##id##', name), x))
                for a, v in x.attrib.items():
                    if a not in ('value', 'index', 'removed'): got.append((a if a != 'Link' else x.tag, v.replace('##id##', name), x))
        memo[key] = got
        return got
    def leads(kind, name):
        all = []
        fs = fields(kind, name)
        if kind in ('Abil', 'Effect', 'Behavior', 'Weapon', 'Turret', 'Accumulator'):
            for f, v, x in fs:
                for k in kinds_for(f, kind):
                    if k == 'Abil' and kind != 'Abil': continue   # an order to another ability, its cooldown: not what it does itself
                    if v in entries[k] and (k, v) != (kind, name): all.append((k, v))
        elif kind == 'Unit':
            for f, v, x in fs:
                if x.tag in ('WeaponArray', 'BehaviorArray') and f in ('WeaponArray', 'BehaviorArray'):
                    k = x.tag[:-5]
                    if v in entries[k]: all.append((k, v))
                if x.tag == 'AbilArray' and f == 'AbilArray' and v in entries['Abil']: all.append(('Abil', v))
        return all
    def walk(starts, most=14):
        far = {s: 0 for s in starts}
        todo = collections.deque(starts)
        while todo:
            at = todo.popleft()
            if far[at] >= most: continue
            for to in leads(*at):
                if to not in far: far[to] = far[at] + 1; todo.append(to)
        return far
    def damages(name):
        return any(e.tag in ('CEffectDamage', 'CEffectCreateHealer', 'CEffectModifyUnit', 'CEffectLaunchMissile', 'CEffectApplyBehavior', 'CEffectSet') for e in entries['Effect'][name])
    table = {}
    # what everybody has: the way home and the mounts; what they lead to is no hero's own
    everybody = {k: walk([('Abil', a) for a in entries['Abil'] if k in a]) for k in ('Hearthstone', 'Mount')}
    common = {e for far in everybody.values() for k, e in far if k == 'Effect'}
    talents_all = {}
    for hero in entries['Hero']:
        buttons = []      # (button, rank, starts)
        unit = None
        trees = []
        for e in entries['Hero'][hero]:
            u = e.find('Unit')
            if u is not None and u.get('value'): unit = u.get('value')
            for a in e.findall('HeroAbilArray'):
                button = a.get('Button') or a.get('Abil')
                if not button: continue
                starts = [('Abil', a.get('Abil'))] if a.get('Abil') in entries['Abil'] else []
                buttons.append((button, 0, starts))
            trees += [t.get('Talent') for t in e.findall('TalentTreeArray') if t.get('Talent')]
        if not trees and not buttons: continue
        unit = unit or 'Hero' + hero
        units = [unit] + [u for u in entries['Unit'] if u.startswith(unit) and u != unit]
        for e in entries['Hero'][hero]:
            for a in e.findall('AlternateUnitArray') + e.findall('VariationUnitArray'):
                if a.get('value'): units.append(a.get('value'))
        named = {b.lower() for b, _, _ in buttons}
        # what the unit's card offers besides: the second presses, the forms
        own_abils, own_behaviors, weapons = [], [], []
        for u in units:
            for f, v, x in fields('Unit', u):
                if x.tag == 'AbilArray' and v in entries['Abil']: own_abils.append(v)
                if x.tag == 'BehaviorArray' and v in entries['Behavior']: own_behaviors.append(v)
                if x.tag == 'WeaponArray' and v in entries['Weapon']: weapons.append(v)
            for e in entries['Unit'].get(u, ()):
                for l in e.iter('LayoutButtons'):
                    face = l.get('Face') or (l.find('Face').get('value') if l.find('Face') is not None else None)
                    cmd = l.get('AbilCmd') or (l.find('AbilCmd').get('value') if l.find('AbilCmd') is not None else None)
                    if face and cmd and cmd.split(',')[0] in entries['Abil']: buttons.append((face, 1, [('Abil', cmd.split(',')[0])]))
        best = {}
        def offer(effect, far, rank, button):
            if not has_name(button) or button in COMMON or 'Mount' in button and rank > 0: return
            if effect in common and not effect.startswith(hero): return
            old = best.get(effect)
            if old is None or (rank, far) < old[0]: best[effect] = ((rank, far), button)
        for button, rank, starts in buttons:
            for (k, name), far in walk(starts).items():
                if k == 'Effect': offer(name, far, rank, button)
        for w in weapons:
            for (k, name), far in walk([('Weapon', w)]).items():
                if k == 'Effect': offer(name, far, 0, '*')
        # a trait without an ability: its button names a behavior of the unit, or the other way round
        traits = [b for b, _, s in buttons if not s]
        for b in own_behaviors:
            button = next((t for t in traits if t == b or b.startswith(t)), None) or next((b2 for b2, _, _ in buttons if b.startswith(b2)), None) or (b if b in entries['Button'] else None) or (traits[0] if len(traits) == 1 and b.startswith(hero) else None)
            if not button: continue
            for (k, name), far in walk([('Behavior', b)]).items():
                if k == 'Effect': offer(name, far, 2, button)
        for a in own_abils:
            button = a if a in entries['Button'] else None
            if button:
                for (k, name), far in walk([('Abil', a)]).items():
                    if k == 'Effect': offer(name, far, 3, button)
        for t in trees:
            starts, face = [], t
            for e in entries['Talent'].get(t, ()):
                if e.find('Face') is not None: face = e.find('Face').get('value')
                for x in e.iter():
                    if x.tag in ('Abil', 'Behavior') and x.get('value') in entries[x.tag]: starts.append((x.tag, x.get('value')))
                    if x.tag == 'Modifications':
                        get = lambda n: x.get(n) or (x.find(n).get('value') if x.find(n) is not None else None)
                        cat, field, value = get('Catalog'), get('Field') or '', get('Value')
                        if value and (cat in KINDS or cat in ('Effect', 'Behavior', 'Unit', 'Abil', 'Weapon')):
                            for k in kinds_for(re.split(r'[\[.]', field)[0], cat):
                                if value in entries[k]: starts.append((k, value))
            talents_all[t] = face
            for (k, name), far in walk(starts).items():
                if k == 'Effect': offer(name, far, 4, face)
            # what the talent alone turns on, by the validators of the effect (PlayerHasTalent)
        for effect, (_, button) in best.items():
            if damages(effect): table[(effect, hero)] = button
    # an effect that asks for a talent before it does anything is the talent's
    asks = {}
    for v, es in entries['Validator'].items():
        for e in es:
            if e.tag == 'CValidatorPlayerTalent' or 'Talent' in e.tag:
                t = next((x.get('value') for x in e.iter() if x.tag in ('Value', 'Talent') and x.get('value') in talents_all), None)
                find = e.find('Find')
                if t and not (find is not None and find.get('value') == '0'): asks[v] = t
    gated = 0
    for (effect, hero), button in list(table.items()):
        es = entries['Effect'][effect]
        if not any(e.tag in ('CEffectDamage', 'CEffectCreateHealer') for e in es): continue
        ts = {asks[x.get('value')] for e in es for x in e.findall('ValidatorArray') if x.get('value') in asks}
        if len(ts) == 1: table[(effect, hero)] = talents_all[ts.pop()]; gated += 1
    # the heroes' other weapons (a form, a mode), and what everybody has on his card: after all that is a hero's own
    some = lambda e: any(x.tag in ('CEffectDamage', 'CEffectCreateHealer', 'CEffectModifyUnit') for x in entries['Effect'][e])
    known = {e for e, _ in table}
    for (k, e), far in walk([('Weapon', w) for w in entries['Weapon']]).items():
        if k == 'Effect' and e not in known and some(e) and 'Weapon' in e or k == 'Effect' and e not in known and some(e) and far < 3: table[(e, '')] = '*'
    for k, e in everybody['Hearthstone']:
        if k == 'Effect' and some(e) and e not in {x[0] for x in table}: table[(e, '')] = 'Hearthstone'
    # The data call an effect after its button. That decides where no reference leads to the effect (it is made by a script or by the program
    # itself), and where one leads there from another button or from the weapon only (a trait that waits for a blow, a talent of another ability).
    heroes = sorted({x[1] for x in table if x[1]}, key=len, reverse=True)
    by_effect = collections.defaultdict(list)
    for e, h in table: by_effect[e].append(h)
    buttons_of_heroes = {b: set(re.findall(WORDS, b)) for b in set(table.values()) | set(talents_all.values()) | {a.get('Button') for h in entries['Hero'] for x in entries['Hero'][h] for a in x.findall('HeroAbilArray') if a.get('Button')} if b != '*' and has_name(b) and b not in COMMON}
    after = other = 0
    for e in entries['Effect']:
        if not some(e): continue
        words = re.findall(WORDS, e)
        hero = next((h for h in heroes if e.startswith(h)), None)
        own = None
        for n in range(len(words), 1 if hero else 2, -1):
            stem = ''.join(words[:n])
            if hero and len(stem) <= len(hero): break
            own = next((b for b in (stem, stem + 'Talent') if has_name(b) and b not in COMMON and b in buttons_of_heroes), None)
            if own: break
        had = by_effect.get(e)
        if had:
            if own:
                for h in had:
                    b = table[(e, h)]
                    if (not h or h == hero or not hero) and b != own and (b == '*' or not e.startswith(b[:-6] if b.endswith('Talent') else b)) and not (b == '*' and 'Weapon' in e and 'Weapon' not in own and not own.endswith('Talent')): table[(e, h)] = own; other += 1
            if had != [''] or table[(e, '')] != '*' or own: continue
        if own: table[(e, hero or '')] = own; after += 1; continue
        # the same words with one more among them: CloudSerpentWeapon.. and LiLiCloudSerpent, JainaWaterElemental.. and JainaSummonWaterElemental
        words = [w for w in words if w not in ('Weapon', 'Damage', 'Create', 'Healer', 'Heal', 'Modify', 'Unit', 'Splash')]
        for n in range(len(words), 1, -1):
            part = set(words[:n])
            found = sorted((b for b in buttons_of_heroes if part <= buttons_of_heroes[b] and len(part - set(re.findall(WORDS, hero or ''))) > 1), key=lambda b: (len(b), b))
            if found:
                if had: del table[(e, '')]
                table[(e, hero or '')] = found[0]; after += 1; break
    print(other, 'by their own name against the references')
    print(after, 'by their own name')
    lines = [f'{e}\t{h}\t{b}' for (e, h), b in sorted(table.items()) if any(x.tag in ('CEffectDamage', 'CEffectCreateHealer', 'CEffectModifyUnit') for x in entries['Effect'][e])]
    pathlib.Path(out).write_text('\n'.join(lines) + '\n', encoding='utf-8', newline='\n')
    print(len(lines), 'lines,', len({l.split('\t')[1] for l in lines}), 'heroes,', gated, 'by a talent, ', len({l.split('\t')[2] for l in lines}), 'buttons')
main(*sys.argv[1:4])
