-- Draws a first pugilist on the open art/fighters/pugiliste.aseprite (made by
-- fighter_template.lua with the look `pugiliste`), a base to redraw by hand: a wrestler,
-- shaven but for a lock tied behind with a ribbon in the club's colour, bare-chested, a
-- short loincloth in the club's colour knotted on the hip, barefoot, his forearms bandaged
-- down to his cestus: steel plates over the knuckles (`leaded-cestus`) or plain leather
-- (`leather-cestus`).
-- Each loadout has its own attack, so its own arms: an uppercut with the leaded cestus, a
-- jab of the back hand then a straight of the front one with the leather one. Both rush
-- alike (the fifth animation, which the other looks have for their throw).
-- Tinted layers are drawn in light grey (the game multiplies them by the fighter's
-- tints: skin, and the club's for the ribbon and the loincloth), the rest in its own
-- colours, in the `_detail` layers.
--
-- The 20 frames follow docs/Formats_graphiques.md (idle, move, attack, death, throw)
-- and the head's movement in data/fighter.ron (`head_frames`): the upper body moves
-- like the head, and in death the whole body turns around the neck as the head does,
-- so that the head the game moves stays on the body. Head layers are drawn on the
-- first frame only, as the game uses that one alone.
--
-- In Aseprite: open art/fighters/pugiliste.aseprite, then run it from File > Scripts.
-- Its drawing replaces what the layers it draws hold (undo with Ctrl+Z).
-- Without the interface:
--   Aseprite.exe -b art/fighters/pugiliste.aseprite
--     --script art/scripts/draw_pugiliste.lua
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

-- Feet (back, front), then for each loadout its wrists and elbows (back, front), before
-- the upper body's move. Death frames take the first one.
local function both(feet, arms)
  return { feet = feet, leaded = arms, leather = arms }
end
local GUARD = { hands = { { 24, 11 }, { 21, 16 } }, elbows = { { 19, 17 }, { 15, 19 } } }
local REST = both({ { 12, 30 }, { 19, 30 } }, GUARD)
local POSES = {
  -- idle
  REST, REST, REST, REST,
  -- move: the guard kept, the fists swaying
  both({ { 11, 30 }, { 20, 30 } }, GUARD),
  both({ { 15, 29 }, { 17, 30 } },
    { hands = { { 23, 11 }, { 22, 16 } }, elbows = { { 18, 17 }, { 16, 19 } } }),
  both({ { 20, 30 }, { 12, 30 } }, GUARD),
  both({ { 17, 30 }, { 15, 29 } },
    { hands = { { 23, 11 }, { 22, 16 } }, elbows = { { 18, 17 }, { 16, 19 } } }),
  -- attack: draw back, strike, full reach (the impact), recover
  { feet = { { 12, 30 }, { 19, 30 } },
    leaded = { hands = { { 24, 11 }, { 13, 20 } }, elbows = { { 19, 17 }, { 12, 17 } } },
    leather = { hands = { { 23, 12 }, { 13, 16 } }, elbows = { { 18, 17 }, { 12, 18 } } } },
  { feet = { { 11, 30 }, { 21, 30 } },
    leaded = { hands = { { 20, 12 }, { 21, 19 } }, elbows = { { 17, 17 }, { 16, 19 } } },
    leather = { hands = { { 26, 13 }, { 17, 17 } }, elbows = { { 20, 14 }, { 14, 18 } } } },
  { feet = { { 10, 30 }, { 22, 30 } },
    leaded = { hands = { { 13, 19 }, { 25, 8 } }, elbows = { { 12, 16 }, { 22, 16 } } },
    leather = { hands = { { 17, 18 }, { 26, 14 } }, elbows = { { 13, 18 }, { 20, 14 } } } },
  { feet = { { 12, 30 }, { 20, 30 } },
    leaded = { hands = { { 21, 14 }, { 23, 11 } }, elbows = { { 17, 17 }, { 20, 17 } } },
    leather = { hands = { { 24, 11 }, { 23, 15 } }, elbows = { { 19, 17 }, { 17, 18 } } } },
  -- death, from the first frame
  nil, nil, nil, nil,
  -- rush: crouch, spring, the lunge (the impact), back on guard
  both({ { 11, 30 }, { 19, 30 } },
    { hands = { { 13, 18 }, { 20, 16 } }, elbows = { { 11, 16 }, { 15, 18 } } }),
  both({ { 8, 30 }, { 21, 30 } },
    { hands = { { 9, 17 }, { 21, 14 } }, elbows = { { 10, 14 }, { 17, 17 } } }),
  both({ { 7, 30 }, { 23, 29 } },
    { hands = { { 10, 18 }, { 24, 15 } }, elbows = { { 10, 14 }, { 22, 16 } } }),
  both({ { 10, 30 }, { 21, 30 } },
    { hands = { { 21, 12 }, { 22, 15 } }, elbows = { { 17, 17 }, { 17, 18 } } }),
}

local function rgb(r, g, b)
  return app.pixelColor.rgba(r, g, b, 255)
end

-- Greys of the tinted layers: the tint at full on LIGHT, darker below.
local LIGHT, MID, SHADE, STUBBLE, LINE = rgb(240, 240, 240), rgb(208, 208, 208),
    rgb(168, 168, 168), rgb(150, 150, 150), rgb(75, 75, 75)
local LEATHER = { hi = rgb(176, 122, 76), mid = rgb(146, 94, 54), dark = rgb(102, 62, 34),
  line = rgb(62, 38, 22) }
local LINEN = { mid = rgb(236, 226, 200), dark = rgb(178, 162, 128) }
local STEEL = { hi = rgb(240, 244, 250), mid = rgb(188, 194, 206), dark = rgb(130, 138, 150),
  line = rgb(50, 54, 66) }
local HAIR = { mid = rgb(40, 30, 24), line = rgb(20, 14, 12) }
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

-- The joints of frame `number` with `loadout` (`leaded` or `leather`), death frames
-- standing as the first one.
local function pose(number, loadout)
  local still = is_death(number)
  local base = POSES[still and 1 or number]
  local move = HEAD_FRAMES[still and 1 or number]
  local bx, by = round(move[1]), round(move[2])
  local arms = base[loadout]
  return {
    bx = bx,
    by = by,
    hip_back = { 15, 21 + by },
    hip_front = { 17, 21 + by },
    foot_back = base.feet[1],
    foot_front = base.feet[2],
    back = { shoulder = { 14 + bx, 14 + by }, elbow = add(arms.elbows[1], bx, by),
      hand = add(arms.hands[1], bx, by) },
    front = { shoulder = { 18 + bx, 14 + by }, elbow = add(arms.elbows[2], bx, by),
      hand = add(arms.hands[2], bx, by) },
  }
end

-- A bent leg's middle joint, the knee ahead.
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

local function draw_arm(image, arm, color)
  line(image, arm.shoulder, arm.elbow, 2, color)
  line(image, arm.elbow, arm.hand, 2, color)
  outline(image, LINE)
end

-- The cestus, over the fist past the wrist.
local FISTS = {
  leaded = function(image, x, y)
    rect(image, x, y, x + 1, y + 3, LEATHER.mid)
    rect(image, x + 2, y, x + 4, y + 3, STEEL.mid)
    rect(image, x + 2, y, x + 4, y, STEEL.hi)
    put(image, x + 4, y + 1, STEEL.hi)
    rect(image, x + 2, y + 3, x + 4, y + 3, STEEL.dark)
    outline(image, STEEL.line)
  end,
  leather = function(image, x, y)
    rect(image, x, y, x + 3, y + 3, LEATHER.mid)
    rect(image, x, y + 1, x + 3, y + 1, LEATHER.hi)
    rect(image, x, y + 3, x + 3, y + 3, LEATHER.dark)
    rect(image, x + 3, y, x + 3, y + 2, LEATHER.hi)
    outline(image, LEATHER.line)
  end,
}

-- The bandages along the forearm, then the cestus.
local function draw_forearm(image, arm, loadout)
  local fist = Image(FRAME, FRAME, ColorMode.RGB)
  FISTS[loadout](fist, arm.hand[1], arm.hand[2] - 1)
  line(image, arm.elbow, arm.hand, 2, { LINEN.mid, LINEN.dark })
  image:drawImage(fist, Point(0, 0))
end

local function draw_torso(image, p)
  local x, y = 12 + p.bx, 13 + p.by
  rect(image, x + 1, y - 1, x + 7, y - 1, MID)
  rect(image, x, y, x + 8, y + 7, MID)
  rect(image, x + 3, y - 2, x + 5, y - 2, SHADE)
  rect(image, x, y, x + 1, y + 7, SHADE)
  rect(image, x + 5, y + 1, x + 7, y + 2, LIGHT)
  for _, abs in ipairs({ { 4, 4 }, { 6, 4 }, { 4, 6 }, { 6, 6 } }) do
    put(image, x + abs[1], y + abs[2], SHADE)
  end
  outline(image, LINE)
end

-- The short loincloth, knotted on the hip.
local function draw_loincloth(image, p)
  local x, y = 12 + math.max(0, math.min(p.bx, 1)), 22 + p.by
  rect(image, x, y - 1, x + 8, y - 1, LIGHT)
  rect(image, x, y, x + 8, y + 1, MID)
  rect(image, x, y + 2, x + 7, y + 2, MID)
  rect(image, x + 4, y + 3, x + 5, y + 3, SHADE)
  for _, fold in ipairs({ 2, 5 }) do
    rect(image, x + fold, y, x + fold, y + 1, SHADE)
  end
  rect(image, x - 1, y - 1, x, y, LIGHT)
  rect(image, x - 1, y + 1, x - 1, y + 2, MID)
  outline(image, LINE)
end

-- The face and neck, with the common look's head shape, as in the first idle frame; the
-- shaven skull darker.
local HEAD_ROWS = { { 3, 15, 19 }, { 4, 14, 20 }, { 5, 13, 21 }, { 6, 12, 21 }, { 7, 12, 21 },
  { 8, 12, 22 }, { 9, 12, 21 }, { 10, 13, 20 }, { 11, 14, 19 }, { 12, 15, 18 } }

local function draw_head(image)
  for _, row in ipairs(HEAD_ROWS) do
    rect(image, row[2], row[1], row[3], row[1], MID)
  end
  rect(image, 15, 12, 17, 13, SHADE)
  rect(image, 14, 4, 18, 4, STUBBLE)
  rect(image, 13, 5, 16, 5, STUBBLE)
  rect(image, 12, 6, 14, 7, STUBBLE)
  outline(image, LINE)
end

local function draw_face(image)
  put(image, 15, 8, SCAR)
  put(image, 20, 7, EYE)
  put(image, 21, 10, rgb(150, 92, 78))
end

-- The lock of hair left behind the skull, and its ribbon.
local function draw_lock(image)
  rect(image, 11, 2, 13, 3, HAIR.mid)
  rect(image, 9, 3, 10, 5, HAIR.mid)
  put(image, 9, 6, HAIR.mid)
  outline(image, HAIR.line)
  for _, mark in ipairs({ { 12, 3 }, { 13, 3 }, { 12, 4 }, { 13, 4 }, { 11, 4 } }) do
    image:drawPixel(mark[1], mark[2], app.pixelColor.rgba(0, 0, 0, 0))
  end
end

local function draw_ribbon(image)
  rect(image, 12, 3, 13, 4, LIGHT)
  put(image, 11, 4, MID)
end

-- What each layer holds, given a frame's joints with its loadout; `head` layers on the
-- first frame only.
local BY_LOADOUT = {
  leaded = {
    leg_back = function(i, p) draw_leg(i, p.hip_back, p.foot_back, SHADE) end,
    body = draw_torso,
    leg_front = function(i, p) draw_leg(i, p.hip_front, p.foot_front, MID) end,
    loincloth = draw_loincloth,
  },
  leather = {},
}
for loadout, layers in pairs(BY_LOADOUT) do
  for side, color in pairs({ back = SHADE, front = MID }) do
    local name = "arm_" .. side .. "_" .. loadout
    layers[name] = function(i, p) draw_arm(i, p[side], color) end
    layers[name .. "_detail"] = function(i, p) draw_forearm(i, p[side], loadout) end
  end
end
local DRAW_HEAD = {
  head = draw_head,
  head_detail = draw_face,
  ribbon = draw_ribbon,
  ribbon_detail = draw_lock,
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
      app.alert { title = "Draw pugilist", text = message }
    else
      print("draw_pugiliste: " .. message)
    end
  end
  if sprite == nil or sprite.width ~= FRAME or sprite.height ~= FRAME
      or #sprite.frames ~= #HEAD_FRAMES or sprite.colorMode ~= ColorMode.RGB then
    return fail("Open art/fighters/pugiliste.aseprite, made by fighter_template.lua.")
  end
  local missing, drawn = {}, false
  for _, names in ipairs({ BY_LOADOUT.leaded, BY_LOADOUT.leather, DRAW_HEAD }) do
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
    return fail("Not a pugilist source, no layer " .. table.concat(missing, ", ") ..
      ": run fighter_template.lua with the look pugiliste.")
  end
  if drawn and app.isUIAvailable then
    local choice = app.alert {
      title = "Draw pugilist",
      text = "Replace what the pugilist's layers hold?",
      buttons = { "Replace", "Cancel" },
    }
    if choice ~= 1 then
      return
    end
  end
  app.transaction("Draw pugilist", function() draw(sprite) end)
  app.refresh()
  if app.params.save == "yes" then
    sprite:saveAs(sprite.filename)
  end
end

main()
