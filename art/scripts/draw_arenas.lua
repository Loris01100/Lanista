-- Draws the arenas' decor, a base to redraw by hand: one sheet for each continent and
-- each make, `wood` for a small colosseum and `stone` for a great one
-- (art/arenas/<continent>_<make>.aseprite, exported to assets/arenas/ under the same
-- name), and what every arena shares: `shadow`, `torch` (four frames side by side) and
-- `glow`, a torch's light on the floor. As docs/Formats_graphiques.md says, 20 px a
-- meter. The places on a sheet are those crates/lanista/src/arena_scene.rs reads.
--
-- Without the interface, from the repository:
--   Aseprite.exe -b --script art/scripts/draw_arenas.lua
-- It replaces every file: once a source is redrawn by hand, take its name out of
-- `CONTINENTS` or `MAKES`, and export it with File > Export As instead.

local floor, min, max, abs = math.floor, math.min, math.max, math.abs

local TILE = 160
local SHEET_W, SHEET_H = 160, 712

-- A continent's colours: its floor and its deep sand (light, plain, dark, darkest), the
-- stone and the wood of its walls (light, plain, dark, line), its banners (cloth, dark
-- cloth, motif) and what its crowd wears.
local CONTINENTS = {
  {
    name = "europe", motif = "diamond",
    sand = { { 236, 206, 150 }, { 226, 193, 135 }, { 214, 179, 120 }, { 196, 160, 102 } },
    deep = { { 222, 176, 108 }, { 206, 158, 92 }, { 188, 140, 78 }, { 166, 120, 64 } },
    stone = { { 236, 226, 204 }, { 206, 188, 158 }, { 158, 138, 110 }, { 92, 74, 56 } },
    wood = { { 176, 128, 78 }, { 138, 94, 54 }, { 92, 60, 34 }, { 44, 28, 18 } },
    banner = { { 176, 38, 36 }, { 126, 24, 28 }, { 232, 186, 76 } },
    crowd = { { 168, 84, 70 }, { 226, 214, 188 }, { 104, 120, 144 }, { 204, 168, 104 }, { 128, 140, 108 } },
  },
  {
    name = "asia", motif = "circle",
    sand = { { 226, 212, 170 }, { 214, 199, 155 }, { 200, 184, 140 }, { 178, 162, 120 } },
    deep = { { 212, 188, 128 }, { 196, 170, 110 }, { 178, 152, 94 }, { 154, 130, 78 } },
    stone = { { 206, 218, 200 }, { 160, 180, 162 }, { 112, 134, 120 }, { 52, 68, 62 } },
    wood = { { 172, 100, 74 }, { 132, 70, 54 }, { 90, 46, 40 }, { 42, 22, 22 } },
    banner = { { 38, 122, 92 }, { 24, 84, 68 }, { 240, 204, 104 } },
    crowd = { { 172, 78, 66 }, { 92, 140, 116 }, { 222, 206, 160 }, { 96, 104, 140 }, { 190, 150, 90 } },
  },
  {
    name = "americas", motif = "pyramid",
    sand = { { 222, 184, 142 }, { 208, 168, 126 }, { 192, 152, 112 }, { 168, 128, 92 } },
    deep = { { 204, 152, 108 }, { 186, 134, 92 }, { 166, 116, 78 }, { 142, 96, 64 } },
    stone = { { 150, 142, 150 }, { 108, 100, 112 }, { 74, 68, 82 }, { 30, 26, 38 } },
    wood = { { 188, 142, 92 }, { 152, 108, 66 }, { 106, 72, 44 }, { 50, 32, 22 } },
    banner = { { 30, 142, 146 }, { 20, 98, 108 }, { 242, 178, 72 } },
    crowd = { { 60, 146, 142 }, { 206, 100, 62 }, { 226, 204, 158 }, { 200, 160, 72 }, { 136, 72, 80 } },
  },
  {
    name = "africa", motif = "zigzag",
    sand = { { 230, 170, 112 }, { 216, 154, 96 }, { 200, 138, 82 }, { 174, 114, 66 } },
    deep = { { 214, 142, 84 }, { 196, 124, 70 }, { 174, 106, 58 }, { 148, 86, 48 } },
    stone = { { 226, 172, 124 }, { 190, 130, 88 }, { 142, 92, 62 }, { 74, 42, 32 } },
    wood = { { 172, 134, 88 }, { 130, 96, 60 }, { 88, 62, 40 }, { 40, 26, 18 } },
    banner = { { 40, 72, 148 }, { 28, 48, 104 }, { 240, 196, 84 } },
    crowd = { { 212, 146, 58 }, { 64, 92, 150 }, { 226, 210, 176 }, { 160, 66, 54 }, { 92, 128, 84 } },
  },
  {
    name = "oceania", motif = "wave",
    sand = { { 242, 226, 194 }, { 232, 213, 178 }, { 218, 197, 160 }, { 194, 172, 138 } },
    deep = { { 226, 200, 154 }, { 210, 182, 136 }, { 190, 162, 118 }, { 164, 138, 98 } },
    stone = { { 176, 182, 184 }, { 128, 138, 144 }, { 88, 98, 106 }, { 38, 46, 54 } },
    wood = { { 208, 174, 116 }, { 168, 132, 82 }, { 118, 88, 54 }, { 56, 40, 28 } },
    banner = { { 216, 98, 66 }, { 160, 62, 46 }, { 250, 230, 190 } },
    crowd = { { 210, 112, 78 }, { 84, 146, 152 }, { 232, 216, 180 }, { 126, 150, 96 }, { 156, 108, 76 } },
  },
}
-- How full its stands are: a small colosseum has empty seats.
local MAKES = { { name = "wood", crowd = 0.6 }, { name = "stone", crowd = 0.88 } }

local SKINS = { { 241, 194, 150 }, { 198, 134, 66 }, { 120, 74, 42 } }
local HAIRS = { { 45, 32, 22 }, { 90, 58, 34 }, { 60, 40, 30 } }
local DARK, IRON = { 24, 16, 14 }, { 92, 80, 72 }

-- Chance from 0 to 1, always the same for a place and a `seed`.
local function hash(x, y, seed)
  local h = (x * 374761393 + y * 668265263 + seed * 982451653) & 0xffffffff
  h = ((h ~ (h >> 13)) * 1274126177) & 0xffffffff
  return ((h ~ (h >> 16)) & 0xffff) / 65535
end

-- Smooth noise over a tile, `cells` bumps wide, its edges joining.
local function noise(x, y, cells, seed)
  local fx, fy = x * cells / TILE, y * cells / TILE
  local ix, iy = floor(fx), floor(fy)
  fx, fy = fx - ix, fy - iy
  fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
  local function at(i, j)
    return hash((ix + i) % cells, (iy + j) % cells, seed)
  end
  return (at(0, 0) * (1 - fx) + at(1, 0) * fx) * (1 - fy)
    + (at(0, 1) * (1 - fx) + at(1, 1) * fx) * fy
end

local function mul(c, k)
  return { min(255, floor(c[1] * k)), min(255, floor(c[2] * k)), min(255, floor(c[3] * k)) }
end

local function canvas(w, h)
  local image = Image(w, h, ColorMode.RGB)
  local c = { image = image }
  function c.set(x, y, color, alpha)
    if x >= 0 and y >= 0 and x < w and y < h then
      image:drawPixel(x, y, app.pixelColor.rgba(color[1], color[2], color[3], alpha or 255))
    end
  end
  function c.rect(x, y, rw, rh, color)
    for j = y, y + rh - 1 do
      for i = x, x + rw - 1 do
        c.set(i, j, color)
      end
    end
  end
  return c
end

local function mix(a, b)
  return { (a[1] + b[1]) // 2, (a[2] + b[2]) // 2, (a[3] + b[3]) // 2 }
end

local function draw_sand(c, top, shades)
  -- Faint patches: strong ones would show that the drawing repeats.
  local light, dark = mix(shades[1], shades[2]), mix(shades[2], shades[3])
  for y = 0, TILE - 1 do
    for x = 0, TILE - 1 do
      local n = noise(x, y, 4, 1) * 0.6 + noise(x, y, 10, 2) * 0.4 + hash(x, y, 8) * 0.06
      local color = n > 0.64 and light or n < 0.36 and dark or shades[2]
      local h = hash(x, y, 4)
      if h < 0.012 then
        color = shades[4]
      elseif h > 0.985 then
        color = shades[1]
      elseif h > 0.97 then
        color = shades[3]
      end
      c.set(x, top + y, color)
    end
  end
  for i = 1, 11 do -- pebbles
    local x, y = floor(hash(i, 1, 60) * 154) + 2, top + floor(hash(i, 2, 60) * 154) + 2
    c.rect(x, y, 2, 1, shades[1])
    c.rect(x, y + 1, 3, 1, shades[4])
  end
  for i = 1, 5 do -- scuffs
    local x, y = floor(hash(i, 3, 61) * 136) + 2, top + floor(hash(i, 4, 61) * 148) + 2
    for j = 0, 6 + floor(hash(i, 5, 61) * 12) do
      c.set(x + j, y + floor(j * 0.4), shades[3])
      if j % 2 == 0 then
        c.set(x + j, y + 1 + floor(j * 0.4), shades[1])
      end
    end
  end
end

-- Ripples: the deep sand is told by its drawing, not only by its colour.
local function draw_deep_sand(c, top, shades)
  for y = 0, TILE - 1 do
    for x = 0, TILE - 1 do
      local bend = 6 * math.sin(x * 2 * math.pi * 3 / TILE + noise(x, y, 3, 5) * 6)
      local wave = floor(y + bend + noise(x, y, 5, 6) * 16) % 16
      local color = shades[2]
      if wave < 2 then
        color = shades[1]
      elseif wave == 10 then
        color = shades[4]
      elseif wave >= 8 and wave < 12 or hash(x, y, 9) < 0.03 then
        color = shades[3]
      end
      c.set(x, top + y, color)
    end
  end
end

-- Whether the motif of a continent has its colour at (x, y) from its middle.
local MOTIFS = {
  diamond = function(x, y)
    local d = abs(x) + abs(y)
    return d < 5 and d > 1
  end,
  circle = function(x, y)
    local d = x * x + y * y
    return d < 22 and d > 5
  end,
  pyramid = function(x, y)
    return y >= -3 and y <= 3 and abs(x) <= floor((y + 5) / 2) + 0.5
  end,
  zigzag = function(x, y)
    return abs(y) < 7 and (floor(abs(x)) + y) % 5 == 0
  end,
  wave = function(x, y)
    return abs(y) < 6 and (y + floor(1.6 * math.sin(x * 1.1) + 0.5)) % 4 == 0
  end,
}

local function draw_north_wall(c, top, mat, wooden, theme)
  c.rect(0, top, TILE, 2, mat[1])
  c.rect(0, top + 2, TILE, 2, mat[2])
  c.rect(0, top + 4, TILE, 2, mat[3])
  for y = 0, 29 do
    for x = 0, TILE - 1 do
      local color
      if wooden then
        local p = x % 10
        color = p == 0 and mat[4] or mul(p < 4 and mat[2] or p < 8 and mul(mat[2], 0.86) or mat[3], 0.9)
        if y == 6 or y == 22 then
          color = mat[3]
        elseif (y == 7 or y == 23) and p == 5 then
          color = { 190, 180, 170 }
        end
      else
        local row = floor(y / 8)
        local shift = x + (row % 2) * 10
        color = (y % 8 == 7 or shift % 20 == 0) and mat[3] or y % 8 == 0 and mat[1] or mat[2]
        if color == mat[2] and hash(floor(shift / 20) % 8, row, 70) < 0.3 then
          color = mul(color, 0.92)
        end
      end
      c.set(x, top + 6 + y, color)
    end
  end
  if not wooden then -- a frieze under the edge, in the banners' colours
    for x = 0, TILE - 1 do
      for y = 0, 3 do
        c.set(x, top + 7 + y, (x + y) % 8 < 4 and mul(theme.banner[2], 1.1) or mul(theme.banner[3], 0.85))
      end
    end
  end
  c.rect(0, top + 35, TILE, 1, mat[4])
end

-- The top of the walls on the other sides, `w` x `h`, lying or standing.
local function draw_edge(c, x, y, w, h, mat, standing)
  c.rect(x, y, w, h, mat[2])
  if standing then
    c.rect(x, y, 2, h, mat[1])
    c.rect(x + w - 2, y, 2, h, mat[3])
    for j = 0, h - 1, 20 do
      c.rect(x, y + j, w, 1, mat[3])
    end
  else
    c.rect(x, y, w, 2, mat[1])
    c.rect(x, y + h - 2, w, 2, mat[3])
    for i = 0, w - 1, 20 do
      c.rect(x + i, y, 1, h, mat[3])
    end
  end
end

-- A row of seats `along` a side, 15 px deep; `near` is where the arena is: "bottom" for
-- the seats above it, "top" below it, "right" and "left".
local function draw_seats(c, x, y, near, row, theme, make, mat)
  local standing = near == "left" or near == "right"
  local base = make.name == "wood" and mat or { mul(mat[1], 0.95), mul(mat[2], 0.95), mat[3] }
  for along = 0, TILE - 1 do
    for deep = 0, 14 do -- from the arena outward
      local color = deep == 0 and base[3] or deep <= 3 and base[1] or deep <= 11 and base[2]
        or mul(base[2], 0.86)
      if make.name == "wood" and (along + row * 13) % 40 == 0 then
        color = base[3]
      end
      if hash(along, deep, 3 + row) < 0.05 then
        color = mul(color, 0.92)
      end
      if near == "bottom" then
        c.set(x + along, y + 14 - deep, mul(color, 0.8))
      elseif near == "top" then
        c.set(x + along, y + deep, mul(color, 0.8))
      elseif near == "right" then
        c.set(x + 14 - deep, y + along, mul(color, 0.8))
      else
        c.set(x + deep, y + along, mul(color, 0.8))
      end
    end
  end
  local seed = row * 4 + (near == "bottom" and 0 or near == "top" and 1 or near == "right" and 2 or 3)
  local step = standing and 10 or 8
  for i = 0, TILE // step - 1 do
    if hash(i, seed, 20) < make.crowd then
      local jx, jy = floor(hash(i, seed, 21) * 2.99) - 1, floor(hash(i, seed, 22) * 1.99)
      local px = standing and x + 7 + jx or x + 4 + i * step + max(jx, 0)
      -- Never past the row: what lies next to it on the sheet is another drawing.
      local py = standing and y + 5 + i * step or y + 8 + jy
      local cloth = mul(theme.crowd[1 + floor(hash(i, seed, 23) * 4.99)], 0.82)
      local skin = mul(SKINS[1 + floor(hash(i, seed, 24) * 2.99)], 0.82)
      local hair = HAIRS[1 + floor(hash(i, seed, 25) * 2.99)]
      c.rect(px - 3, py, 6, 4, cloth)
      c.rect(px + 2, py, 1, 4, mul(cloth, 0.8))
      c.rect(px - 3, py + 4, 6, 1, mul(cloth, 0.7))
      c.rect(px - 2, py - 4, 4, 4, skin)
      c.rect(px - 2, py - 5, 4, 2, hair)
      if hash(i, seed, 26) < 0.14 then -- arms up
        c.rect(px - 4, py - 5, 1, 6, skin)
        c.rect(px + 3, py - 5, 1, 6, skin)
      end
    end
  end
end

-- A stair between the seats, its steps lying or standing.
local function draw_stairs(c, x, y, mat, standing)
  for j = 0, 14 do
    for i = 0, 14 do
      local step, side = standing and i or j, standing and j or i
      local color = step % 5 == 0 and mat[3] or step % 5 == 1 and mat[1] or mat[2]
      if side == 0 or side == 14 then
        color = mat[3]
      end
      c.set(x + i, y + j, mul(color, 0.8))
    end
  end
end

-- A pillar 1.2 m in radius, its middle at (28, 40) of its 56 x 66 px: its plinth, its
-- shaft broken low enough to hide little of who stands behind.
local function draw_pillar(c, x, y, mat, wooden)
  local cx, cy, base, shaft, height = x + 24, y + 38, 24, 19, 14
  for j = -base, base + 6 do
    for i = -base, base + 8 do
      local dx, dy = i - 7, j - 4
      if dx * dx + dy * dy <= base * base then
        c.set(cx + i, cy + j, { 0, 0, 0 }, 80)
      end
    end
  end
  for j = -base, base - 1 do
    for i = -base, base - 1 do
      local d = (i + 0.5) ^ 2 + (j + 0.5) ^ 2
      if d <= base * base then
        c.set(cx + i, cy + j, d > (base - 1.6) ^ 2 and mat[4] or i + j > 14 and mat[3]
          or i + j < -18 and mat[1] or mat[2])
      end
    end
  end
  for h = 0, height do
    for j = -shaft, shaft do
      for i = -shaft, shaft do
        local d, side = i * i + j * j, i / shaft
        if d <= shaft * shaft + 6 and (h == height or j >= 0) then
          local color
          if h == height then
            color = d > (shaft - 2) ^ 2 and mat[1] or d > (shaft - 6) ^ 2 and d < (shaft - 4) ^ 2 and mat[3]
              or mat[2]
            if wooden and d < (shaft - 9) ^ 2 and d > (shaft - 11) ^ 2 then
              color = mat[3]
            end
          else
            color = abs(side) > 0.93 and mat[4] or side < -0.35 and mat[1] or side < 0.4 and mat[2] or mat[3]
            if wooden and (h == 4 or h == 10) then
              color = IRON
            elseif not wooden and (i + 60) % 6 == 0 then
              color = mul(color, 0.86)
            end
          end
          c.set(cx + i, cy + j - h, color)
        end
      end
    end
  end
end

local function draw_doors(c, x, y, mat)
  for j = 0, 35 do -- in the wall, seen from the front: 40 x 36
    for i = 0, 39 do
      local dx = i - 19.5
      local arch = function(r)
        return abs(dx) < r and (j >= 20 or dx * dx + (j - 20) ^ 2 <= r * r)
      end
      if arch(15) then
        c.set(x + i, y + j, (i % 7 == 2 or j % 9 == 8) and IRON or DARK)
      elseif arch(19) then
        c.set(x + i, y + j, (abs(dx) > 18 or j < 3) and mat[3] or mat[1])
      end
    end
  end
  c.rect(x, y + 36, 40, 12, DARK) -- from above, the others: 40 x 12
  for i = 5, 34, 6 do
    c.rect(x + i, y + 37, 1, 10, IRON)
  end
  c.rect(x, y + 36, 3, 12, mat[1])
  c.rect(x + 37, y + 36, 3, 12, mat[1])
end

local function draw_banner(c, x, y, theme)
  local cloth, dark, motif = table.unpack(theme.banner)
  for j = 0, 22 do
    for i = 0, 13 do
      if j < 17 or abs(i - 6.5) < (23 - j) * 1.1 then
        local color = (i == 0 or i == 13) and dark or cloth
        if j < 2 or MOTIFS[theme.motif](i - 6.5, j - 10) and i > 0 and i < 13 then
          color = motif
        end
        c.set(x + i, y + j, color)
      end
    end
  end
end

local function save(c, name)
  local sprite = Sprite(c.image.width, c.image.height, ColorMode.RGB)
  sprite.cels[1].image = c.image
  sprite:saveAs("art/arenas/" .. name .. ".aseprite")
  sprite:saveCopyAs("assets/arenas/" .. name .. ".png")
  sprite:close()
end

for _, theme in ipairs(CONTINENTS) do
  for _, make in ipairs(MAKES) do
    local wooden = make.name == "wood"
    local mat = wooden and theme.wood or theme.stone
    local c = canvas(SHEET_W, SHEET_H)
    draw_sand(c, 0, theme.sand)
    draw_deep_sand(c, 160, theme.deep)
    draw_north_wall(c, 320, mat, wooden, theme)
    draw_edge(c, 0, 356, TILE, 10, mat, false)
    for row = 0, 3 do
      draw_seats(c, 0, 366 + row * 15, "bottom", row, theme, make, mat)
      draw_seats(c, 0, 426 + row * 15, "top", row, theme, make, mat)
      draw_seats(c, row * 15, 486, "right", row, theme, make, mat)
      draw_seats(c, 60 + row * 15, 486, "left", row, theme, make, mat)
    end
    draw_edge(c, 120, 486, 10, TILE, mat, true)
    draw_stairs(c, 130, 486, mat, false)
    draw_stairs(c, 145, 486, mat, true)
    draw_pillar(c, 0, 646, mat, wooden)
    draw_doors(c, 56, 646, mat)
    draw_banner(c, 96, 646, theme)
    save(c, theme.name .. "_" .. make.name)
  end
end

-- Under a fighter, in its 32 x 32 px frame.
local shadow = canvas(32, 32)
for y = 0, 31 do
  for x = 0, 31 do
    if ((x - 15.5) / 10) ^ 2 + ((y - 28) / 4) ^ 2 <= 1 then
      shadow.set(x, y, { 30, 16, 10 }, 100)
    end
  end
end
save(shadow, "shadow")

local torch = canvas(48, 24)
for f = 0, 3 do
  local x, lean = f * 12, ({ 0, 1, 0, -1 })[f + 1]
  local high = ({ 0, 1, 2, 1 })[f + 1]
  torch.rect(x + 5, 13, 3, 10, { 84, 52, 34 })
  torch.rect(x + 7, 13, 1, 10, { 50, 30, 22 })
  torch.rect(x + 4, 12, 5, 2, IRON)
  torch.rect(x + 3, 7, 7, 5, { 230, 96, 30 })
  torch.rect(x + 4 + lean, 4, 5, 6, { 244, 140, 40 })
  torch.rect(x + 5 + lean, 3 - high, 2, 3 + high, { 250, 176, 56 })
  torch.rect(x + 5, 7, 3, 4, { 255, 238, 170 })
end
save(torch, "torch")

-- Light in steps, their edges broken up pixel by pixel.
local glow = canvas(200, 200)
for y = 0, 199 do
  for x = 0, 199 do
    local d = math.sqrt((x - 99.5) ^ 2 + (y - 99.5) ^ 2) / 100
    if d < 1 then
      local light = (1 - d) ^ 2 * 12
      local step = floor(light + hash(x, y, 99) * 0.9)
      if step > 0 then
        glow.set(x, y, { 255, 150, 70 }, min(255, step * 11))
      end
    end
  end
end
save(glow, "glow")
