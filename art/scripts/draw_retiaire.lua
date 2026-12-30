-- Draws a first retiarius on the open art/fighters/retiaire.aseprite (made by
-- fighter_template.lua with the look `retiaire`), a base to redraw by hand: a fisherman,
-- bareheaded under a headband in the club's colour, a small leather guard on the
-- shoulder, a rope belt, a loincloth in the club's colour, barefoot. He holds a barbed
-- trident in the front hand and, in the back one, his net (`trident-net`) or a dagger,
-- the net then folded at the belt (`trident-dagger`).
-- Each loadout has its own attack, so its own arms: a thrust of the trident, or the
-- dagger, the trident held back meanwhile. Both throw the net (the fifth animation).
-- `reach_*` is the back arm of the frames where it passes in front of the body,
-- `arm_back_*` of the others.
-- Tinted layers are drawn in light grey (the game multiplies them by the fighter's
-- tints: skin, and the club's for the headband and the loincloth), the rest in its own
-- colours, in the `_detail` layers or the plain layers (net, dagger, trident).
--
-- The 20 frames follow docs/Formats_graphiques.md (idle, move, attack, death, throw)
-- and the head's movement in data/fighter.ron (`head_frames`): the upper body moves
-- like the head, and in death the whole body turns around the neck as the head does,
-- so that the head the game moves stays on the body. Head layers are drawn on the
-- first frame only, as the game uses that one alone. The hair is the common one
-- (assets/fighters/hair), left as it is.
--
-- In Aseprite: open art/fighters/retiaire.aseprite, then run it from File > Scripts.
-- Its drawing replaces what the layers it draws hold (undo with Ctrl+Z).
-- Without the interface:
--   Aseprite.exe -b art/fighters/retiaire.aseprite
--     --script art/scripts/draw_retiaire.lua
-- (the param save=yes saves the file afterwards).

local FRAME = 32

-- `head_pivot` and `head_frames` of data/fighter.ron: the neck, and for each frame the
-- head's move (right, down) and turn (degrees, clockwise).
local NECK = { 16, 12 }
local HEAD_FRAMES = {
  { 0, 0, 0 }, { 0, 1, 0 }, { 0, 1, 0 }, { 0, 0, 0 },
  { 0, 0, 0 }, { 0, 1, 0 }, { 0, 0, 0 }, { 0, 1, 0 },
  { -1, 0, 0 }, { 0, 0, 0 }, { 1, 0, 0 }, { 0, 0, 0 },
  { -2.7, 0.1, -22.5 }, { -4.6, 2.4, -45 }, { -4.9, 7.3, -67.5 }, { -3, 12, -90 },
  { -1, 2, -5 }, { 1, 3, 10 }, { 2, 2, 15 }, { 1, 1, 5 },
}
-- The frames of death, drawn as the first one turned around the neck.
local DEATH = { first = 13, last = 16 }

-- Feet (back, front), then for each loadout its hands (back, front) before the upper
-- body's move: `reach` when the back arm passes in front of the body, `level` when the
-- trident is thrust ahead instead of upright. `net` is where the net opens as it is
-- thrown (its middle and half sizes); without it, `thrown` leaves the hand empty.
-- Death frames take the first one.
local HOLD = { back = { 10, 19 }, front = { 24, 18 } }
-- The trident held back, the other hand at work.
local ASIDE = { 8, 20 }
local function both(feet, hold)
  return { feet = feet, net = hold, dagger = hold }
end
local REST = both({ { 12, 30 }, { 19, 30 } }, HOLD)
local POSES = {
  -- idle
  REST, REST, REST, REST,
  -- move
  both({ { 11, 30 }, { 20, 30 } }, { back = { 9, 19 }, front = { 24, 18 } }),
  both({ { 15, 29 }, { 17, 30 } }, { back = { 10, 19 }, front = { 24, 18 } }),
  both({ { 20, 30 }, { 12, 30 } }, { back = { 11, 19 }, front = { 23, 18 } }),
  both({ { 17, 30 }, { 15, 29 } }, { back = { 10, 19 }, front = { 24, 18 } }),
  -- attack: draw back, thrust, full reach (the impact), recover
  { feet = { { 12, 30 }, { 19, 30 } },
    net = { back = { 11, 19 }, front = { 17, 16 }, level = true },
    dagger = { back = { 11, 17 }, front = ASIDE } },
  { feet = { { 11, 30 }, { 21, 30 } },
    net = { back = { 11, 18 }, front = { 20, 15 }, level = true },
    dagger = { back = { 19, 16 }, front = ASIDE, reach = true } },
  { feet = { { 10, 30 }, { 22, 30 } },
    net = { back = { 10, 18 }, front = { 22, 15 }, level = true },
    dagger = { back = { 22, 15 }, front = ASIDE, reach = true } },
  { feet = { { 12, 30 }, { 20, 30 } },
    net = { back = { 10, 19 }, front = { 20, 16 }, level = true },
    dagger = { back = { 19, 17 }, front = ASIDE, reach = true } },
  -- death, from the first frame
  nil, nil, nil, nil,
  -- throw: the net swung back low, up and opening, let go (the impact), the arm follows
  both({ { 12, 30 }, { 19, 30 } }, { back = { 10, 18 }, front = ASIDE }),
  both({ { 12, 30 }, { 20, 30 } },
    { back = { 21, 9 }, front = ASIDE, reach = true, net = { 24, 6, 5, 3 } }),
  both({ { 11, 30 }, { 21, 30 } },
    { back = { 21, 10 }, front = ASIDE, reach = true, net = { 26, 11, 3.6, 5 } }),
  both({ { 12, 30 }, { 21, 30 } },
    { back = { 21, 14 }, front = ASIDE, reach = true, thrown = true }),
}

local function rgb(r, g, b)
  return app.pixelColor.rgba(r, g, b, 255)
end

-- Greys of the tinted layers: the tint at full on LIGHT, darker below.
local LIGHT, MID, SHADE, LINE = rgb(240, 240, 240), rgb(208, 208, 208),
    rgb(168, 168, 168), rgb(75, 75, 75)
local LEATHER = { hi = rgb(176, 122, 76), mid = rgb(146, 94, 54), dark = rgb(102, 62, 34),
  line = rgb(62, 38, 22) }
local CORD = { hi = rgb(236, 222, 180), mid = rgb(196, 176, 126), dark = rgb(132, 110, 70),
  line = rgb(84, 66, 40) }
local LEAD = rgb(96, 100, 112)
local WOOD = { mid = rgb(170, 118, 70), dark = rgb(124, 80, 44) }
local STEEL = { hi = rgb(240, 244, 250), mid = rgb(188, 194, 206), dark = rgb(130, 138, 150),
  line = rgb(50, 54, 66) }
local BRONZE = rgb(186, 130, 54)
local SCAR = rgb(184, 104, 96)
local EYE = rgb(36, 26, 20)

local function round(v)
  return math.floor(v + 0.5)
end

local function put(image, x, y, color)
  if x >= 0 and y >= 0 and x < FRAME and y < FRAME then
    image:drawPixel(x, y, color)
  end
end

local function rect(image, x0, y0, x1, y1, color)
  for y = y0, y1 do
    for x = x0, x1 do
      put(image, x, y, color)
    end
  end
end

-- Squares of `size` px along the segment from `a` to `b`; `colors` alternate.
local function line(image, a, b, size, colors)
  if type(colors) ~= "table" then
    colors = { colors }
  end
  local dx, dy = b[1] - a[1], b[2] - a[2]
  local steps = math.max(math.abs(dx), math.abs(dy), 1)
  for i = 0, steps do
    local x, y = round(a[1] + dx * i / steps), round(a[2] + dy * i / steps)
    rect(image, x, y, x + size - 1, y + size - 1, colors[i % #colors + 1])
  end
end

local function is_drawn(image, x, y)
  return x >= 0 and y >= 0 and x < FRAME and y < FRAME
      and app.pixelColor.rgbaA(image:getPixel(x, y)) > 0
end

-- A 1 px line around what the image holds.
local function outline(image, color)
  local marks = {}
  for y = 0, FRAME - 1 do
    for x = 0, FRAME - 1 do
      if not is_drawn(image, x, y) and (is_drawn(image, x - 1, y)
            or is_drawn(image, x + 1, y) or is_drawn(image, x, y - 1)
            or is_drawn(image, x, y + 1)) then
        table.insert(marks, { x, y })
      end
    end
  end
  for _, mark in ipairs(marks) do
    image:drawPixel(mark[1], mark[2], color)
  end
end

local function add(point, dx, dy)
  return { point[1] + dx, point[2] + dy }
end

local function is_death(number)
  return number >= DEATH.first and number <= DEATH.last
end

-- The joints of frame `number` with `loadout` (`net` or `dagger`), death frames
-- standing as the first one.
local function pose(number, loadout)
  local still = is_death(number)
  local base = POSES[still and 1 or number]
  local move = HEAD_FRAMES[still and 1 or number]
  local bx, by = round(move[1]), round(move[2])
  local hold = base[loadout]
  return {
    bx = bx,
    by = by,
    shoulder_back = { 14 + bx, 13 + by },
    shoulder_front = { 18 + bx, 13 + by },
    hip_back = { 15, 21 + by },
    hip_front = { 17, 21 + by },
    foot_back = base.feet[1],
    foot_front = base.feet[2],
    hand_back = add(hold.back, bx, by),
    hand_front = add(hold.front, bx, by),
    reach = hold.reach,
    level = hold.level,
    net = hold.net and { hold.net[1] + bx, hold.net[2] + by, hold.net[3], hold.net[4] },
    thrown = hold.thrown,
    throwing = number > DEATH.last,
  }
end

-- A bent limb's middle joint: the elbow behind and below, the knee ahead.
local function elbow(shoulder, hand)
  return { round((shoulder[1] + hand[1]) / 2) - 1, round((shoulder[2] + hand[2]) / 2) + 1 }
end

local function knee(hip, foot)
  local dx, dy = foot[1] - hip[1], foot[2] - hip[2]
  local bend = 1 + math.max(0, 9 - math.sqrt(dx * dx + dy * dy))
  return { round((hip[1] + foot[1]) / 2 + bend), round((hip[2] + foot[2]) / 2) }
end

local function draw_leg(image, hip, foot, color)
  local ankle = { foot[1], foot[2] - 2 }
  local k = knee(hip, foot)
  line(image, hip, k, 2, color)
  line(image, k, ankle, 2, color)
  rect(image, foot[1], foot[2] - 1, foot[1] + 2, foot[2], color)
  outline(image, LINE)
end

-- A cord around the ankle.
local function draw_anklet(image, foot)
  rect(image, foot[1], foot[2] - 3, foot[1] + 1, foot[2] - 3, CORD.mid)
end

local function draw_arm(image, shoulder, hand, color)
  local e = elbow(shoulder, hand)
  line(image, shoulder, e, 2, color)
  line(image, e, hand, 2, color)
  rect(image, hand[1], hand[2], hand[1] + 1, hand[2] + 1, LIGHT)
  outline(image, LINE)
end

-- Bands around the forearm down to the wrist.
local function draw_bands(image, shoulder, hand, colors)
  local e = elbow(shoulder, hand)
  local sign = function(v) return v > 0 and 1 or (v < 0 and -1 or 0) end
  local wrist = { hand[1] - sign(hand[1] - e[1]), hand[2] - sign(hand[2] - e[2]) }
  line(image, e, wrist, 2, colors)
end

-- The leather bracer, and the guard on the shoulder.
local function draw_front_detail(image, p)
  local x, y = p.shoulder_front[1], p.shoulder_front[2]
  rect(image, x - 1, y - 1, x + 2, y, LEATHER.hi)
  rect(image, x - 1, y + 1, x + 3, y + 1, LEATHER.dark)
  rect(image, x, y + 2, x + 3, y + 2, LEATHER.mid)
  outline(image, LEATHER.line)
  draw_bands(image, p.shoulder_front, p.hand_front, { LEATHER.dark, LEATHER.hi })
end

-- The net gathered in the hand, its weights hanging; opening as it is thrown.
local function draw_net(image, p)
  if p.net then
    local cx, cy, rx, ry = table.unpack(p.net)
    for y = 0, FRAME - 1 do
      for x = 0, FRAME - 1 do
        local dx, dy = (x - cx) / rx, (y - cy) / ry
        if dx * dx + dy * dy <= 1 then
          put(image, x, y, ((x + y) % 4 == 0 or (x - y) % 4 == 0) and CORD.hi or CORD.dark)
        end
      end
    end
    outline(image, CORD.line)
  elseif not p.thrown then
    local x, y = p.hand_back[1], p.hand_back[2] + 1
    for row = 0, 7 do
      local half = math.min(3, 1 + row // 2)
      for shift = -half, half do
        local cord = (x + shift + y + row) % 3 == 0 or (x + shift - y - row) % 3 == 0
        put(image, x + shift, y + row, cord and CORD.hi or CORD.dark)
      end
    end
    outline(image, CORD.line)
    for shift = -3, 3, 2 do
      put(image, x + shift, y + 8, LEAD)
    end
  end
end

-- The net folded at the belt, there until it is thrown.
local function draw_folded_net(image, p)
  if p.throwing then
    return
  end
  local x, y = 11 + p.bx, 21 + p.by
  for row = 0, 4 do
    for shift = 0, 3 do
      put(image, x + shift, y + row, (row + shift) % 2 == 0 and CORD.hi or CORD.dark)
    end
  end
  outline(image, CORD.line)
end

-- The dagger in the back hand, low, or level when it strikes; sheathed for the throw,
-- the hand then holding the net.
local function draw_dagger(image, p)
  if p.throwing then
    return draw_net(image, p)
  end
  local dx, dy = -0.6, 0.8
  if p.reach then
    dx, dy = 1, 0
  end
  local x, y = p.hand_back[1] + (p.reach and 1 or 0), p.hand_back[2] + (p.reach and 0 or 1)
  local at = function(t, n) return round(x + dx * t - dy * n), round(y + dy * t + dx * n) end
  local dot = function(t, n, color)
    local px, py = at(t, n)
    put(image, px, py, color)
  end
  for t = -1, 1 do
    dot(t, 0, LEATHER.dark)
  end
  for n = -1, 1 do
    dot(2, n, BRONZE)
  end
  for t = 3, 7 do
    dot(t, 0, t % 2 == 0 and STEEL.mid or STEEL.hi)
  end
  outline(image, STEEL.line)
end

-- The trident through the front hand, upright or level: a wooden shaft and three
-- barbed tines.
local function draw_trident(image, p)
  local dx, dy, ahead, behind = 0, -1, 16, 11
  if p.level then
    dx, dy, ahead, behind = 1, 0, 8, 19
  end
  local x, y = p.hand_front[1] + (p.level and 0 or 1), p.hand_front[2]
  local dot = function(t, n, color)
    put(image, x + dx * t - dy * n, y + dy * t + dx * n, color)
  end
  for t = -behind, ahead - 6 do
    dot(t, 0, t % 4 == 0 and WOOD.dark or WOOD.mid)
  end
  for n = -2, 2 do
    dot(ahead - 5, n, STEEL.mid)
  end
  for n = -2, 2, 2 do
    local length = n == 0 and 5 or 4
    for t = 1, length do
      dot(ahead - 5 + t, n, t == length and STEEL.hi or STEEL.mid)
    end
  end
  dot(ahead - 2, -3, STEEL.dark)
  dot(ahead - 2, 3, STEEL.dark)
  outline(image, STEEL.line)
end

local function draw_torso(image, p)
  local x, y = 12 + p.bx, 13 + p.by
  rect(image, x + 1, y - 1, x + 7, y - 1, MID)
  rect(image, x, y, x + 8, y + 8, MID)
  rect(image, x + 3, y - 2, x + 5, y - 2, SHADE)
  rect(image, x, y, x + 1, y + 8, SHADE)
  rect(image, x + 5, y + 1, x + 7, y + 2, LIGHT)
  for _, abs in ipairs({ { 4, 4 }, { 6, 4 }, { 4, 6 }, { 6, 6 } }) do
    put(image, x + abs[1], y + abs[2], SHADE)
  end
  outline(image, LINE)
end

local function draw_scar(image, p)
  local x, y = 12 + p.bx, 13 + p.by
  put(image, x + 2, y + 3, SCAR)
  put(image, x + 3, y + 4, SCAR)
end

-- The loincloth, longer at the back, open on the front leg.
local function draw_loincloth(image, p)
  local y = 22 + p.by
  rect(image, 12, y, 20, y + 1, MID)
  rect(image, 12, y + 2, 14, y + 4, MID)
  put(image, 13, y + 5, SHADE)
  rect(image, 18, y + 2, 20, y + 2, SHADE)
  for _, x in ipairs({ 14, 17, 19 }) do
    rect(image, x, y, x, y + 1, SHADE)
  end
  outline(image, LINE)
end

-- The rope belt, its end hanging.
local function draw_rope(image, p)
  local x, y = 12 + p.bx, 21 + p.by
  line(image, { x, y }, { x + 8, y }, 1, { CORD.hi, CORD.line })
  put(image, x + 7, y + 1, CORD.hi)
  put(image, x + 7, y + 2, CORD.mid)
end

-- The face and neck, with the common look's head shape, as in the first idle frame.
local HEAD_ROWS = { { 3, 15, 19 }, { 4, 14, 20 }, { 5, 13, 21 }, { 6, 12, 21 }, { 7, 12, 21 },
  { 8, 12, 22 }, { 9, 12, 21 }, { 10, 13, 20 }, { 11, 14, 19 }, { 12, 15, 18 } }

local function draw_head(image)
  for _, row in ipairs(HEAD_ROWS) do
    rect(image, row[2], row[1], row[3], row[1], MID)
  end
  rect(image, 15, 12, 17, 13, SHADE)
  outline(image, LINE)
end

local function draw_face(image)
  put(image, 20, 7, EYE)
  put(image, 21, 10, rgb(150, 92, 78))
end

-- The headband over the hair, knotted behind.
local function draw_headband(image)
  for _, mark in ipairs({ { 11, 6 }, { 10, 7 }, { 9, 8 } }) do
    put(image, mark[1], mark[2], MID)
  end
  outline(image, LINE)
  rect(image, 12, 5, 21, 5, LIGHT)
  rect(image, 12, 6, 14, 6, SHADE)
end

-- What each layer holds, given a frame's joints with its loadout; `head` layers on the
-- first frame only.
local DRAW = {
  leg_back = function(i, p) draw_leg(i, p.hip_back, p.foot_back, SHADE) end,
  leg_back_detail = function(i, p) draw_anklet(i, p.foot_back) end,
  body = draw_torso,
  body_detail = draw_scar,
  leg_front = function(i, p) draw_leg(i, p.hip_front, p.foot_front, MID) end,
  leg_front_detail = function(i, p) draw_anklet(i, p.foot_front) end,
  loincloth = draw_loincloth,
  loincloth_detail = draw_rope,
  net = draw_net,
}
local DRAW_DAGGER = {
  dagger = draw_dagger,
  net_belt = draw_folded_net,
}
local BY_LOADOUT = { net = DRAW, dagger = DRAW_DAGGER }
for loadout, layers in pairs(BY_LOADOUT) do
  -- The back arm goes to one layer or the other, whether it is in front of the body.
  for name, reach in pairs({ arm_back_ = false, reach_ = true }) do
    layers[name .. loadout] = function(i, p)
      if (p.reach or false) == reach then
        draw_arm(i, p.shoulder_back, p.hand_back, SHADE)
      end
    end
    layers[name .. loadout .. "_detail"] = function(i, p)
      if (p.reach or false) == reach then
        draw_bands(i, p.shoulder_back, p.hand_back, { CORD.mid, CORD.line })
      end
    end
  end
  layers["trident_" .. loadout] = draw_trident
  layers["arm_front_" .. loadout] = function(i, p)
    draw_arm(i, p.shoulder_front, p.hand_front, MID)
  end
  layers["arm_front_" .. loadout .. "_detail"] = draw_front_detail
end
local DRAW_HEAD = {
  head = draw_head,
  head_detail = draw_face,
  headband = draw_headband,
}

-- `image` turned by `angle` degrees clockwise around the neck, then moved by (dx, dy).
local function turn(image, angle, dx, dy)
  if angle == 0 and dx == 0 and dy == 0 then
    return image
  end
  local out = Image(FRAME, FRAME, ColorMode.RGB)
  local a = math.rad(-angle)
  local c, s = math.cos(a), math.sin(a)
  for y = 0, FRAME - 1 do
    for x = 0, FRAME - 1 do
      local qx, qy = x + 0.5 - NECK[1] - dx, y + 0.5 - NECK[2] - dy
      local sx = math.floor(qx * c - qy * s + NECK[1])
      local sy = math.floor(qx * s + qy * c + NECK[2])
      if is_drawn(image, sx, sy) then
        out:drawPixel(x, y, image:getPixel(sx, sy))
      end
    end
  end
  return out
end

local function find_layer(sprite, name)
  for _, layer in ipairs(sprite.layers) do
    if layer.name == name then
      return layer
    end
  end
  return nil
end

local function clear(sprite, layer)
  for _, cel in ipairs(layer.cels) do
    sprite:deleteCel(cel)
  end
end

local function draw(sprite)
  for loadout, layers in pairs(BY_LOADOUT) do
    for name, paint in pairs(layers) do
      local layer = find_layer(sprite, name)
      clear(sprite, layer)
      for number, frame in ipairs(sprite.frames) do
        local image = Image(FRAME, FRAME, ColorMode.RGB)
        paint(image, pose(number, loadout))
        if is_death(number) then
          local move = HEAD_FRAMES[number]
          image = turn(image, move[3], move[1], move[2])
        end
        if not image:isEmpty() then
          sprite:newCel(layer, frame, image, Point(0, 0))
        end
      end
    end
  end
  for name, paint in pairs(DRAW_HEAD) do
    local layer = find_layer(sprite, name)
    clear(sprite, layer)
    local image = Image(FRAME, FRAME, ColorMode.RGB)
    paint(image)
    sprite:newCel(layer, sprite.frames[1], image, Point(0, 0))
  end
end

local function main()
  local sprite = app.activeSprite
  local function fail(message)
    if app.isUIAvailable then
      app.alert { title = "Draw retiarius", text = message }
    else
      print("draw_retiaire: " .. message)
    end
  end
  if sprite == nil or sprite.width ~= FRAME or sprite.height ~= FRAME
      or #sprite.frames ~= #HEAD_FRAMES or sprite.colorMode ~= ColorMode.RGB then
    return fail("Open art/fighters/retiaire.aseprite, made by fighter_template.lua.")
  end
  local missing, drawn = {}, false
  for _, names in ipairs({ DRAW, DRAW_DAGGER, DRAW_HEAD }) do
    for name in pairs(names) do
      local layer = find_layer(sprite, name)
      if layer == nil then
        table.insert(missing, name)
      elseif #layer.cels > 0 then
        drawn = true
      end
    end
  end
  if #missing > 0 then
    table.sort(missing)
    return fail("Not a retiarius source, no layer " .. table.concat(missing, ", ") ..
      ": run fighter_template.lua with the look retiaire.")
  end
  if drawn and app.isUIAvailable then
    local choice = app.alert {
      title = "Draw retiarius",
      text = "Replace what the retiarius's layers hold?",
      buttons = { "Replace", "Cancel" },
    }
    if choice ~= 1 then
      return
    end
  end
  app.transaction("Draw retiarius", function() draw(sprite) end)
  app.refresh()
  if app.params.save == "yes" then
    sprite:saveAs(sprite.filename)
  end
end

main()
