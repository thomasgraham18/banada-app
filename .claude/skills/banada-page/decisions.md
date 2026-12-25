# What Thomas decided about how Banada looks, moves and sounds

The record of every lasting design decision: what holds, since when, and what it replaced. Read the areas you touch before you draw or build, and tick them off before you show anything.

**Every design decision is written here on the day Thomas makes it**, by whoever hears it, before the work on it starts. Change the line, put the old rule under "Replaced", and take the old rule out of every other skill. A decision only counts as written down when it is here **and** on the project's notes checklist, where Thomas's own words and the message are (`#` numbers below). If the two differ, the checklist wins.

Thomas read this record on December 25, 2026 and agreed with it. The line on Mr. Walrus's lettering could be read two ways, so that one and others like it were reworded the same day. Nothing they decided was changed. **Write each line so that someone who wasn't there can read it only one way.**

This repo is public. No secrets, no hidden surprises, no friends' names, no private links. Those stay on the checklist.

Dates are Halifax time, December 2026. This is what Thomas decided, not what is built: the checklist says what the app really does. "(later)" marks what was known to be waiting for a coming build when the line was written.

## The look

| What holds | Since | Replaced |
|---|---|---|
| Blocky neon: things are built from square blocks with glowing edges and dim sides ("Minecraft blocky neon"). Icons, buildings, trophies, shop things, the block worlds. Skill `banada-neon-art` | 24 | Matte sticker art. No stickers anywhere |
| Characters and what they wear stay soft and round: buddies, Mr. Walrus, the cats, hats, glasses, scarves | 24 | |
| Blocky neon is the last change of look before 1.0. If Thomas floats another, push back kindly | 24 | |
| Every page has the style of the Igloo 21 screen: its colours, lines, keys and room. An ordinary page gets no felt or chips. First a playable drawing, then Thomas's yes, then the app exactly like it | 24 | Building first, showing later |
| Night navy, thin neon lines, room, one coral main button a page with dark words | 20, filled since 24 | Coral outline only |
| No filled or see-through blue panels, no box in a box | 22 | |
| It fits and looks right at every window size: 960x660, 1280x800, 1366x768, 1720x1300, 1920x1080, 3440x1440. Only the look itself matters more | 24 | |
| Cramped is the fault Thomas names most, then not centred, then too busy | 24 | |
| Tooltips are glowing cards in the colour of what they explain, never a wall of text. Rules cards have the same style (#313, #316) | 24 | Plain grey boxes |
| A short tip is centred with even space all round | 24 | |
| Whatever Mr. Walrus says, anywhere in the app, is written in the same lettering as the "Ask Mr. Walrus" button. Only the lettering is the same: the button itself, which tells you your best move, is only at the blackjack table (#317) | 24 | |
| Nothing half-finished is visible to friends | 24 | |
| The mouse is a white pixel mitten: it points, opens over what you can pick up, closes when you hold it. The open one hangs low, so a chip's number stays readable. Settings > Look turns it off | 25 | Windows' own mouse, and its four arrows over chips |

## Home and the sidebar

| What holds | Since | Replaced |
|---|---|---|
| Home is one village in the snow with your buddy, friends' igloos and what you bought | 23 | Cards and lists |
| Floor, snow, sky and background stay. Igloos and buildings are redrawn in neon blocks (later) | 24 | Sticker igloos |
| Depth when the mouse moves, snow that piles up, sparks, real weather and time of day | 24 | |
| On Home and on its own page your buddy shows once: it isn't on the signpost there as well | 24 | Buddy on page and signpost |
| The sidebar is a wooden signpost with arrow signs, the buddy below, the village running on behind it, no hard edge | 24 | Grouped list |
| One "Files" sign. PC tools live in Settings > This PC. No version number, no PC card | 24 | A sign for each tool |
| A fourth small icon folds it. Folded: icons only, no words (#213) | 24 | |
| A Games tab beside Brick by Brick opens the game room | 24 | |
| Clicking your shell balance switches between every digit and a short form ("5 billion"). It never pushes what stands next to it (#200) | 23 | |

## The game room

| What holds | Since | Replaced |
|---|---|---|
| Only Igloo 21, Hold'em and Brick by Brick, and Plinko when it is ready. The others are hidden everywhere, never deleted | 24 | Eleven games |
| The left side is a board, with blocks that play when you point at them (later) | 25 | The lines and icons there |
| Fair games is linked from each game's rules | 24 | A button in the room |

## Igloo 21

The full rules are in the skill `banada-game-table`.

| What holds | Since | Replaced |
|---|---|---|
| One big, nearly square table: straight sides, round corners, seen in perspective, room all round | 24 | The long half-round table |
| **Everything you own stays inside the felt's real edge, round corners included**, however tall the stack and wherever it is thrown (#7) | 24 | |
| Real felt with card suits, "Banada" as a very faint outline in our script | 24 | Plain blue |
| The rules stand on a board at the right | 24 | Lettering across the felt |
| Your own chip stack, which stands for the shells you have: massive, far left, spread out, **colours mixed inside every pile**, no amounts, up to 130 chips (#92 to #96) | 24 | Rows of one colour. A small stack. Amounts on chips |
| Your buddy sits at the bottom right | 24 | |
| Chips keep their perspective and thick edge, and lie exactly in the middle of their ring | 24 | |
| Hit, Stand and the others look like keyboard keys and say only the move. Hit mint, Stand coral, in the middle; Double, Split, Surrender centred above | 24 | Wide bars with explanations. Chip-shaped buttons |
| **Key letters stand slightly outside the key's edge, on every key** (#55) | 24 | Letters inside, in the corner |
| Letters: W hit, S or Space stand, A split, D double, E Ask Mr. Walrus or take insurance, S no insurance, X surrender, Z undo, C clear, F max, R repeat, 1 to 5 chips | 24 | H, S, D, P, R |
| No mouse needed: a chip's number twice bets it, Shift, Ctrl, Alt and a number for the side bets, arrows between hands | 24 | |
| A key glows steadily with a soft circling light only when its move has just become possible. When you can split, only Split glows | 24 | A pulse. Glow on several |
| **The ring round the hand being played, the spot you point at and the spots with chips are purple** | 24 | Green, mint, blue |
| Advice on your best move shows only when you press "Ask Mr. Walrus" | 24 | A line that shows by itself. A switch in Rules |
| Max goes in four presses: your bet, its side bets, the other hands, their side bets. Each hand may have the full highest bet | 24 | One top bet for all hands |
| Deal says "Deal" and the amount, nothing else, and stays coral | 24 | "Same as last time", "win 1 plus 165" |
| Bets are cleared after a round, a clear Repeat brings them back | 24 | Bets that stay |
| "You lose", small and red, top left. Each hand says Lose or Bust | 24 | "Walrus wins" and sums |
| A result stays 2.5 seconds alone, 7.5 with friends, and can be skipped | 24 | |
| Cards turn face down, slide together, go to a discard pile. Space gets to the next hand | 24 | Cards vanish. A curtain |
| Mr. Walrus peeks at his face-down card only when the rules call for it, and not every time. Now and then he gives you a suspicious look. Nothing on screen counts cards or hints at it | 24 | A peek every hand |
| The box the cards come from: black see-through glass, neon edge, white igloo. A penguin swaps it when it runs low | 24 | Brass, blue igloo |
| Chips can be tossed, juggled with a count from three, spilled, stacked by hand, and bounce off their area's edge | 24 | Tricks from a list |
| The area you can throw chips in is one L shape. Its edge shows only where a chip meets it | 24 | Two overlapping boxes |
| Card corners bend, the felt plays a note for each place, Mr. Walrus and your buddy can be poked (#115 to #118) | 24 | |
| Chips you can't afford: an empty spot with a ring that fills towards the price (later) | 24 | Greyed out |
| New players start with chips of 5, 10 and 25. Chips get bigger as you get richer, and your village's earnings never set a chip you can't pay for | 24 | Sized by the village |
| With friends it is the same table. You see your own stack and nobody else's, and nobody else sees yours | 24 | A second design |
| On a blackjack the cards glow, chips burst out and your buddy cheers | 24 | |
| Wins count up with climbing notes. When a lot is riding, Mr. Walrus turns his hidden card slowly | 24 | |
| Your chips burn more the more you bet and the more you win in a row. More is fine when it's earned. No yellow light rays | 24 | |

## Hold'em, Brick by Brick, Plinko

| What holds | Since | Replaced |
|---|---|---|
| Hold'em gets the Igloo 21 table, chips and care (later) | 24 | Its own older table |
| A bet stays in your ring, exactly the chips you put there, and you see it move to the pot. Pot, Half and Max only size a raise | 24 | |
| Brick by Brick: a big pink neon cube that loses bricks and fills again, loose bricks to throw, Hunter on his wall | 24 | The big thing you tap. The island and trees |
| Plinko: your own chips on igloo blocks, a deep soft thock, the room goes dark and two spotlights blaze (later) | 24 | Shells and round pegs. Yellow rays |

## Icons and badges

| What holds | Since | Replaced |
|---|---|---|
| App icons are neon cubes: Banada blue with an igloo, Admin purple tower, Panel orange server, Minecraft green tree | 24 | Mr. Walrus, the old B |
| By the Windows clock: your buddy's head in an open neon ice cube (later) | 24 | |
| Small buttons (bell, help, settings, fold) are thin neon outlines (later) | 24 | |
| Treats are neon blocks. The shell stays round | 24 | |
| Level badges are neon faces in square frames, special units in black. A badge is centred and fully inside its box everywhere | 24 | |

## Buddies and the player card

| What holds | Since | Replaced |
|---|---|---|
| Models in Mr. Walrus's inked style, still the same animal | 24 | The older models |
| Cloth moves only when the buddy moves | 24 | A constant breeze |
| By themselves buddies make small moves now and then and react a little at the table. Big moves and dances only when you pick them on the wheel | 24 | |
| At Igloo 21, right-click your own buddy for a wheel of eight moves. Alone now, at the friends' table later | 24 | |
| A buddy's aura is a soft light along its edge and one thing of its own, such as a ribbon. Nothing spins round it | 24 | Spinning rings and hearts |
| One player card everywhere, a tall neon room with small rooms under it | 24 | Pop-ups |
| Names are typed in a neon box, with a filter | 24 | The scroll wheel |
| An age your buddy hasn't reached is never named to a friend anywhere in the app. It says when ("In 44 days") with "A surprise" under it (#367). Ages already reached keep their names. Banada Admin names them all | 25 | "Elder griffin" under the last block |
| The name of an animal or an age has its capitals where it stands alone as a title or label: "Elder Griffin" (#368). In the middle of a sentence it is an ordinary word: "a griffin" | 25 | "Elder griffin" |

## Pages

| Page | What holds | Since |
|---|---|---|
| Pantry | Nana's stall: striped awning, Nana and buddy standing on the counter, no empty space (later). Replaced three designs Thomas refused | 24 |
| Snow Market | The "hotbar" page: six tabs (New, Wear, Buddy corner, Games, Village, Together) stand on one night scene, two labelled rows of slots under it, one panel with the one coral button. Empty slots stay on purpose, more things come after 1.0. Cards and chips are one Games tab. What you pick stands in the scene before you buy it. The little colour picker for finishes stays | 25 |
| Files | One page with a switch. The shelves, for any kind of file (later) | 25 |
| Movies | The whole page redone, also inside a movie (later) | 24 |
| Mods | A crate into the toolbox, or Install. New layout, same crates (later) | 24 |
| Minecraft | A block island that builds itself while it downloads. Without an igloo, left breaks, right places, middle picks (later) | 24 |
| First Minecraft start | A small world on a neon block, three clicks to play, two eyes in the ice (later) | 24 |
| About | No loose "icon by the clock" block (later) | 24 |
| Settings | One search box that finds any option | 24 |
| Boards, Levels, Fair games | Boards is a podium, Levels a mountain your buddy climbs, Fair games shows the odds as 100 chips | 24 |
| The tour | A hopping neon arrow at exactly what to click, never over words. A rigged practice hand (later). Replaced the green arrow | 24 |
| Banada Admin | Looks like the friends' app, hides nothing from Thomas. Thomas sees pictures before it is built | 24 |
| Discord bot | New look for its cards, the same words, fewer banners | 24 |

## Sound

The full rules are in the skill `banada-game-sounds`.

| What holds | Since | Replaced |
|---|---|---|
| **Nothing cracks like a whip**, in any clip, bed or fire, at the table, on Home or anywhere (#140) | 24, everywhere since 25 | |
| Fix only the sound Thomas named. Never touch one they love | 24 | |
| Music sits in the background and never gets louder when a layer joins | 24 | |
| Igloo 21 has its own song: dreamy, with the warm bass. Every other page and game has Kevin MacLeod's quiet music, with a pause button (#152, later) | 24 | MacLeod at the blackjack table |
| Cards and chips have the approved casino recordings, buttons a soft thock of our own (later) | 24 | A bought keyboard pack |
| Voices are human. Buddies speak Driftish, fast. Mr. Walrus speaks plain words with one light British accent, always | 24 | Beeps, 8-bit, made-up noises at the table |
| Two voices never talk at the same time | 24 | |
| Every new sound is heard by Thomas from the app itself before a build | 25 | |

## Words

| What holds | Since | Replaced |
|---|---|---|
| A button is one or two words. Explanations go in a tip, and only if someone would wonder | 24 | |
| Don't babysit: say a limit only when someone runs into it | 24 | |
| No hearts, no girly things, no long dashes. For gamers in their twenties and thirties | 22 | |
