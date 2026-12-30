-- Draws the retiarius's net, a base to redraw by hand: art/effects/net.aseprite, two
-- 32 x 32 px frames, exported side by side to assets/effects/net.png (64 x 32 px): open
-- in flight, then fallen over a fighter it holds, drawn on top of the fighter. As
-- docs/Formats_graphiques.md says, in its own colours, 20 px a meter.
--
-- Without the interface, from the repository:
--   Aseprite.exe -b --script art/scripts/draw_net.lua
-- It replaces both files: once the source is redrawn by hand, export it with
-- File > Export Sprite Sheet instead (By Rows, 2 columns, no border).

local FRAME = 32

local function rgb(r, g, b)
  return app.pixelColor.rgba(r, g, b, 255)
end

local CORD, RIM, SHADOW = rgb(236, 222, 180), rgb(196, 176, 126), rgb(84, 66, 40)
local LEAD = { hi = rgb(150, 156, 170), line = rgb(36, 36, 44) }

local function put(image, x, y, color)
  if x >= 0 and y >= 0 and x < FRAME and y < FRAME then
    image:drawPixel(x, y, color)
  end
end

-- Cords crossing every 8 px in the shape `inside`, a rope along its edge, open between
-- them so that what is under the net still shows.
local function mesh(image, inside)
  for y = 0, FRAME - 1 do
    for x = 0, FRAME - 1 do
      if inside(x, y) then
        local edge = not (inside(x - 1, y) and inside(x + 1, y) and inside(x, y - 1)
          and inside(x, y + 1))
        if edge then
          put(image, x, y, RIM)
        elseif (x + y) % 8 == 0 or (x - y) % 8 == 0 then
          put(image, x, y, CORD)
        elseif (x + y) % 8 == 1 and (x - y) % 8 ~= 1 then
          put(image, x, y, SHADOW)
        end
      end
    end
  end
end

local function weights(image, places)
  for _, place in ipairs(places) do
    local x, y = place[1], place[2]
    for _, side in ipairs({ { -1, 0 }, { 1, 0 }, { 0, -1 }, { 0, 1 } }) do
      put(image, x + side[1], y + side[2], LEAD.line)
    end
    put(image, x, y, LEAD.hi)
  end
end

local function draw_open(image)
  mesh(image, function(x, y)
    local dx, dy = (x - 16) / 13, (y - 16) / 9
    return dx * dx + dy * dy <= 1
  end)
  weights(image, { { 3, 16 }, { 29, 16 }, { 7, 9 }, { 25, 9 }, { 7, 23 }, { 25, 23 },
    { 16, 7 }, { 16, 25 } })
end

-- Over the head, spreading down to the ground.
local function draw_held(image)
  mesh(image, function(x, y)
    return y >= 2 and y <= 30 and math.abs(x - 16) <= math.min(5 + (y - 2) * 0.36, 13)
  end)
  weights(image, { { 4, 30 }, { 10, 30 }, { 16, 30 }, { 22, 30 }, { 28, 30 } })
end

local function main()
  local folder = app.fs.filePath(debug.getinfo(1, "S").source:sub(2))
  local root = app.fs.filePath(app.fs.filePath(folder))
  local sprite = Sprite(FRAME, FRAME, ColorMode.RGB)
  sprite:newEmptyFrame(2)
  sprite.layers[1].name = "net"
  local sheet = Image(FRAME * 2, FRAME, ColorMode.RGB)
  for index, paint in ipairs({ draw_open, draw_held }) do
    local image = Image(FRAME, FRAME, ColorMode.RGB)
    paint(image)
    sprite:newCel(sprite.layers[1], sprite.frames[index], image, Point(0, 0))
    sheet:drawImage(image, Point((index - 1) * FRAME, 0))
  end
  for _, kind in ipairs({ "art", "assets" }) do
    app.fs.makeAllDirectories(app.fs.joinPath(root, kind, "effects"))
  end
  sprite:saveAs(app.fs.joinPath(root, "art", "effects", "net.aseprite"))
  sheet:saveAs(app.fs.joinPath(root, "assets", "effects", "net.png"))
end

main()
