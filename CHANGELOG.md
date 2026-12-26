# Changelog

All notable changes to this project are recorded here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
numbers releases by how big they are (see "Version numbers" in `agent.md`), not strictly by
Semantic Versioning.

## [Unreleased]

### Added
- **Banada has its own little tune:** four notes you hear when you come Home, when your buddy hatches, when something is finished in Brick by Brick and on a rare hand at Igloo 21.
- **Your buddy talks:** pick one of eight voices under Settings > Sound. It grows up with your buddy, your buddy's temper changes how some lines sound, and the box shows the words you hear.

### Changed
- Igloo 21's song has soft piano answers and brushes, and its ice and pulse parts rise and fall over the whole song.
- Home and the igloo sound more like winter: new wind, fire, room and footsteps.
- Chips vary a little in pitch and loudness, so no two takes sound quite the same.
- Plinko's pegs leave each other more room when many chips fall, with the thock in the middle and the notes spread out.
- Brick by Brick's songs gain instruments that follow the chords being played.
- Polar Pulse's Nights play at a more even loudness.
- The top of the volume slider is a touch quieter, so that everything playing at once doesn't distort. Up to the starting level it is unchanged.
- On Home, whoever speaks gets the box over their own head, with their name, and does a little hop. Someone who isn't there stays quiet.

### Fixed
- **Home:** on a slower PC, a buddy's shadow stays at its feet and walks along with it.

## [0.142.0] - 2026-12-26

### Added
- **Brick by Brick has its own music:** three songs that take turns and are made as they play, so they never loop. The notes your bricks sing are in tune with it. The **Music** key at the top pauses it.
- Keep knocking on Mr. Walrus's table and in the end he has something to say about it.
- Igloo 21 on your own: knocking on the felt hurries the dealing and the animations along, a little more with each knock, and it eases back when you stop. The cards and results are the same.
- Mr. Walrus deals in a new way.
- Igloo 21: after three "No thanks" to insurance in a row, Mr. Walrus offers to stop asking. Turn it back on in Rules.
- Igloo 21: "Review" between rounds lists each choice of the last one against the book, green or red.
- Igloo 21 and poker: Restack stays readable and pressable when chips lie on it.
- **Build a house on the Minecraft island:** planks, glass, a door and a roof, picked from a row of nine blocks under the island. It saves by itself, and "Start over" makes the island whole again.
- **Prestige camos** for cards and chips: ten moving looks, one for each prestige. They are earned only, never sold. Pick them in the Snow Market's new Camos tab; friends see the one on your cards.

### Changed
- Game Night and the friends' tables hear of a new or closed table within a few seconds, and a table still waiting to start goes a few minutes after its host does.
- The light that runs round a key goes once when the key lights up, then only every 10 seconds.
- Voices are louder, the buddies' and Mr. Walrus's alike, and Home's wind, fire and footsteps step back while somebody speaks.
- Fair games is new: deal or drop a hundred and watch them land, with the odds in plain words and what a hot Plinko run can do. The full table of numbers is behind "All the numbers".
- Breaking a block on the Minecraft island has a new sound, one for each kind of block.
- The Pick a game page is new: every game lies on Mr. Walrus's own table. Point at one and its cloth, light and buttons are there. Fair games has a key of its own.
- **Home:** the land, the sea and the sky are made of blocks now, by night, at dawn, by day and at dusk. There are three backgrounds, a polar sunset, block mountains and a frozen waterfall, and everyone has the same one at a time.
- **Home:** the things by your igloo and in the village stand further apart, so less of them hides behind something else.
- **Levels:** the first prestige now comes in the first couple of days, and each one after takes longer. No level costs more than before, and nobody loses any progress.
- **Levels:** they are open from the very start instead of on your fourth day.

### Fixed
- Home: light moves inside the skating ice and round the fishing hole again.
- The tour: your first real bet at Igloo 21 has the hopping arrow too, and the arrows keep hopping until you press.
- Plinko's lamps swing to a 100x and wait while your chip can still get there.
- In Plinko, a number typed into At once, Floor or Ceiling now counts even if you click a key straight away.
- Buddies give a little squash when they come down from a jump or are put down.
- At a friends' table, the buddies turn to the card being dealt and to whoever just won.
- One emote no longer twitches on the youngest kraken.
- Stroking a buddy shows: it leans into your hand and wags its tail.
- Igloo 21 and Hold'em: a big win counts up in the same electric purple as the total bet, not gold.
- Igloo Hold'em: a chip you put down stays that chip, beside what you have bet already, with its own amount. A note under your ring says what it comes to ("20 more to call", "That's a raise"), and Call or Raise lights up once it is enough.
- Igloo Hold'em: "You're in for" shows everything you have put in this hand, and all your chips are counted at the top right.
- Igloo Hold'em: Mr. Walrus explains each new thing once, the first time it happens.
- Igloo Hold'em: a big win fans your two cards in purple neon, and the number burns.
- Igloo 21 and Hold'em: the fire under a big win's number no longer ends in a straight line.

### Behind the scenes
- **Banada Admin:** the small page on the owner's own PC picks Home's background for everyone.

## [0.141.0] - 2026-12-26

### Added
- **Playtest link:** somebody without Discord can be invited to try Igloo 21, Hold'em and Plinko on their own.

### Behind the scenes
- **Banada Admin:** a small page on the owner's own PC opens and closes the playtest and picks the three buddies a friend chooses from.

## [0.140.1] - 2026-12-26

### Fixed
- Igloo 21 and poker: bursting a stack of chips while another chip was still coming to rest could close Banada.

## [0.140.0] - 2026-12-25

<!-- release: big -->

### Added
- Igloo 21 shows your total bet in lit cursive under "Place your bet", purple, then pink as it grows, and the button just says Deal.
- Banada starts about half as loud as before. The new volume turns it back up.
- **Settings > Sound:** a page of its own with the volume of all of Banada, and a slider and a mute each for music, voices, cards, chips, fire and wind, Plinko and bricks, buttons and Windows pop-ups. What you had chosen stays.
- Hold right click and your mouse is a solid thing among your chips: shove them and knock stacks over.
- Your chip corner is one L with no wall inside it, and your mouse stays on the chips you hold.
- Chips stay where you let go, a flick throws them, and they bounce and roll. A mess stays until you pick it up or restack.
- A burst pile stays burst: no chip pulls itself back into a stack.
- An empty place at Igloo 21 is a neon plus instead of "+ hand".
- With several split hands at Igloo 21, the cards stay much bigger.
- **Settings > Sound:** a page of its own with the volume of all of Banada, and a slider and a mute each for music, voices, cards, chips, fire and wind, Plinko and bricks, buttons and Windows pop-ups. What you had chosen stays.
- **Sound at the tables:** the Sound key at the top of every table drops a small panel with one volume for all of Banada, a mute and the room sound. The same volume is in Settings.
- **Brick by Brick:** when the ice is full, a loose brick you can't see melts first, not one you just knocked out by the pointer.
- At Igloo 21 a side bet's win stays up almost two seconds longer, while the hand goes on.
- At Igloo 21 a round now ends on a card in the middle of the table that breaks the total down: your main bet, each hand and each side bet. A side bet's win waits on a purple plate by its spot and slides into the card.
- **Buddy names**: more unkind words are turned down.
- **A new shell:** your shells are a pink and violet scallop now, everywhere they show.
- **This PC**: a chosen app shows a real tick.
- A blackjack on an odd bet of 1-shell chips pays the half shell, rounded your way (25 pays 38).
- In very tall, narrow windows your chip stack stands up the left, not along the bottom.
- Your chip stack no longer stands under the left hand's bets.
- A bought deck shows on the card box, and its covered cards keep a whole suit.
- The big chip is matte black in every chip set, each in its own design.
- At Igloo 21's friends' table your chip stack is a proper stack up the left again.
- At Igloo 21: hands waiting their turn are darker instead of see-through, Left reaches the empty left place, and the table says what is left for another hand.
- At Igloo 21, Mr. Walrus's slow card turn is saved for rounds that could go either way, and he only sometimes peeks under his hidden card.
- **While you were out:** come home and what your crew cut counts up, each job says what it brought, and Collect (or Space) sends the shells flying into your purse.
- **Cleaned out at Igloo 21:** when you can't cover the smallest chip, Mr. Walrus says so kindly, each chip shows how long until your village brings it, and B opens Brick by Brick.
- At Igloo 21: Repeat shows its R, Space answers No thanks, Ask Mr. Walrus answers during insurance, and a push reads "last 0".
- At Igloo 21, after Mr. Walrus asks for a tip he waits a few seconds before anything more, grumbles only now and then, and answers a tip.
- At Igloo 21 a blackjack fans your two cards out in electric purple neon and counts the win in purple, instead of throwing a ring of chips.
- At Igloo 21, "No thanks" to insurance or even money is lit like the offer instead of looking grayed out.
- At Igloo 21, holding a chip lights the Tip box instead of laying a box over Mr. Walrus.
- At Igloo 21 your spare chips stand up the whole left side while nothing lies on the left place.
- At Igloo 21, Double and Surrender stand joined in the middle and slide aside to let Split in.
- At Igloo 21, split hands beside other places share one row, so none lies over another, off the table or in your chips.
- At Igloo 21's friends' table you get your full time to bet, even when a friend bets the moment a round ends.
- **A mitten for a mouse:** it points, opens over anything you can pick up and closes when you hold it. Settings > Look turns it off.
- At Igloo 21's friends' table, Place your bet waits until the last round's cards are swept away.
- Playing Igloo 21 by the book now says what it paid, quietly under your shells: “Smart play +69”, with a shell. A hand you asked Mr. Walrus about doesn’t get it.
- Igloo 21 keeps a running total under your shells: how far up or down your bets are since you sat down.
- Your chip stack no longer turns all one colour at some purse sizes.
- At Igloo 21 the Tip button keeps clear of Mr. Walrus's doorway, and your chips keep off the used cards' spot.
- At Igloo 21's friends' table the React key keeps clear of the other keys, friends' names sit under their buddies' paws, and a split of yours no longer hides a friend's total.
- Igloo 21 in a tall window keeps a big stack on your left: smaller chips and many more piles, among friends too.
- **Twelve new name tag frames** in the Snow Market, such as Tactical, Night Ops and Night Drive. Point at one and your buddy's sign wears it.
- Igloo 21 has things to play with while you think: bend a card's corner, poke Mr. Walrus or your buddy, knock on the felt (a heavy, soft thock, deeper on the near side), and a flipped chip from your stack now tumbles.
- **Chips you can't afford yet** at Igloo 21 are empty spots with a ring that fills as you get closer, and the chip drops in once it's yours. The Tactical set keeps them classified, with a black bar over the number.
- **Your Discord profile tells on you:** it says which Banada game you're at, with a picture for each and a line from
  Mr. Walrus about your streaks, your blackjacks and who's at the table. A Get Banada button sits under it. The
  switch in Settings still turns it all off.
- **Big wins at the friends' table:** your own wins count up and burn there too, Mr. Walrus turns his card slowly when a lot of yours is riding, and rare hands you win with friends go in your book.
- **A practice hand on the tour:** Mr. Walrus's first hand of Igloo 21 with you is on his own shells, and nothing of yours is on it.
- **Background music:** the quiet Kevin MacLeod tracks now play around the whole of Banada, with a neon **Music** key at the top to pause them (remembered) and a switch under Settings > Sound. Igloo 21's own song and Polar Pulse take over on their pages, and it stops while anything else plays or the window isn't in front.
- **The igloo's fire crackles** softly under Hold'em and Brick by Brick too, and in the game room, and goes on as you walk from one to the next. The **Room sound** key is on their pages as well.
- **A blackjack's cards glow** gold at Igloo 21 while the chips burst.
- **A ceiling for Plinko's Auto**, next to the floor: once your purse goes over it, Auto turns off.
- **Plinko** in Mr. Walrus's game room: drop a chip down the ice and it pays by the slot it lands in, up to 100 times the chip. Every drop helps fill his arch, which pours free chips. Fair games shows the odds of every slot.
- Downloads shows a picture or the first lines of a text file before you fetch it, and marks what was put up in the last week. Banada Admin makes these when it publishes.

### Changed
- Every button's words stand in its middle; the key that presses it is a small badge on its top left corner.
- Buying one level now asks first when it takes most of your shells, as buying many does.
- Your buddy has one rare line fewer.
- In Plinko, a chip that lands on 1x now ends on a soft low note. 0.2 and 0.4 stay quiet.
- What your buddy grows into next is a surprise until it gets there: its walk counts the days and says no more.
- The names of ages and animals have their capitals.
- **Story, Collection and About** each have a color of their own beside Today, so you notice they are there. The small switches on the game pages and on Minecraft's page look the same.
- **Request help** looks new: the pop-up says plainly that the other person will see your screen and use your PC, and the bars, the Stop button, the friends list, the guestbook and WinUtil's lists have the same rounded boxes.
- **Mr. Walrus is a real 3D figure now**, everywhere he shows up: soft skin, a woven vest, ivory tusks, gold buttons, and eyes with lids that blink, wink and look around. No dark outline and no sticker edge. He moves just as he did.
- **Igloo Hold'em has a new table**, solo and with friends: Mr. Walrus deals, the chips fly, you size a raise
  by laying chips in your ring, and the friends' table has the Rules and the room's sound too.
- **The Snow Market looks new:** six tabs over a night scene, where whatever you pick stands beside your igloo before you buy it. Card decks and chips are together under Games, and everything the village does together is under Together.
- **Everything for your igloo and the village is built out of blocks now**, on Home too: the sled, the lights, the moon, the kite and all the rest. What you made gold is still gold.
- The old neon name tag, the card backs and the ice chips left the shop. If you have them, you keep them and can still use them.
- **The Pantry is Nana Moss's stall:** a sign and awning of neon blocks over everyone, the treats in the counter, the jar and your buddy standing on it, and the tricks on a board beside them.
- **Home is built out of blocks:** your igloo, your friends' igloos, the trees, the fire, the lamps, the flags and everything on the square are stacked neon blocks now. A friend's door is lit while they're in and dark while they're away.
- **Your buddy's Today page is calmer:** the things that earn points are pictures with a few words, without boxes. Nearly yours is three in a row, Won so far shows your latest achievements beside your trophies, and Came to the door is a plain list.
- **The Collection is tidied:** trophies and keepsakes stand on two shelves in new block pictures, hats stand on one shelf, and the achievements fit a normal screen without scrolling.
- The Rules list every key at Igloo 21, Hold'em and Plinko.
- **Your buddy reacts at Igloo 21 by itself,** alone and at the friends' table: a fist pump or happy hops when you win, a spin and a bow for a blackjack, a smile for a small win, sometimes a shrug when you lose. Its temper decides how often, and between hands it looks about, stretches and scratches.
- **Files looks new:** everything to download stands on neon shelves as a block for its kind, newest first, and what you click comes up large beside them. A folder lists its files, each with its own Get. Send files loads your files as blocks on a ledge.
- **Movies & shows looks new:** a title you press gets the whole page, with its poster on the ice, four cubes for how far it has got, a block for each season and a row of others under it.
- **No more sticker icons:** the signs, the games, the shops, Settings, the PC tools, the treats and every trophy are neon blocks now. Brick by Brick is the Banada cube.
- **Your buddy by the Windows clock** looks out of an ice cube, so Banada is easier to spot there.
- The small buttons at the foot of the sidebar are square outlines, like the start screen's, and light up in their own colour.
- Thaw & Order is put away for now: its card in the game room, its line on Home and its switch in Settings. Nothing you have is lost.
- **A new player card for your buddy and every friend:** the buddy stands in a tall neon room, with level, shells, hats and
  how you met in little rooms under it. A sleeping friend's buddy really sleeps, and Prestige got a button worth pressing.
  The card's old back with best games and PC details is gone.
- **Name your buddy anything:** type the name yourself, or take one of three ideas. Mr. Walrus turns down the rude ones.
- **The simple first screen looks new:** a little neon block world stands beside the button and builds itself while Minecraft downloads. Drag it to turn it, click a block to make it hop. Somebody is still stuck in the ice.
- **The tour points in neon cubes:** two hopping chevrons of little blocks and a thin mint outline in place of the big green arrow. They settle down after a few seconds.
- Your buddy's About page is shorter: the picture of its icon by the clock is gone.
- **Brick by Brick:** the brick you click is always the one that goes, also from the middle of the cube and when you click fast.
- Brick by Brick sounds new: a deep thock for every tap with a note that climbs toward the burst, softer when you click fast, and a matching sound for everything else on the page.
- **Mods looks new:** every game is on one wall, each with its own shelf of crates, and the mod you pick has a card with its buttons beside them. Drag a crate onto the card to install it.
- The game room's list of games is now a board: each game says who is there or waiting when someone is, and its block moves when you point at it.
- **Build on the Minecraft island** while the pack downloads: left click breaks a block, right click places it, middle click picks one. The igloo made room, and the trees, flag and fire are blocks too.
- **Banada's own click:** buttons now make a key click of our own, made in code.
- **Sound is balanced everywhere:** voices come through clearly over the music, sleepy buddies really whisper, and the wind and fire on Home stay behind the music.
- The bar across the top writes every place's name in every window, the smallest one too.

### Removed
- Downloads: the "Downloaded before" list and the "Use Downloads folder" button. What you have now says "Downloaded" where it stands.

### Fixed
- In Plinko, Mr. Walrus no longer says "That is your floor" over and over while Auto is on.
- **Send files**: a folder dropped on the page is sent, packed into one ZIP, and no longer refused.
- King's Bounty at Igloo 21 says what wins: two cards worth 10 each.
- At the friends' Igloo 21 table, the reactions stand on a panel of their own, and Escape or a click beside it puts them away. In a tall window they no longer cover a friend.
- Watching a full Igloo 21 table, the clock shows its seconds.
- At Igloo 21 and Hold'em, a very large shell count stays on one line in the smallest window, in figures and in words.
- Hold'em's fire goes quiet when you leave a big win, and its Fair games link opens Hold'em's page.
- A buddy can be called Cummings or Peniston.
- Mr. Walrus's longer lines at Igloo 21 are level with the Ask button, and in the smallest window your last result stays beside them.
- "Find a setting" finds Report a problem and Credits too.
- At Igloo Hold'em, your own buddy, a friend's buddy at the solo table and the names of the month's winners open their player card too, and the game waits while you read one.
- At Igloo Hold'em, what a buddy says no longer covers the dealer's button, a bet or anyone's cards, in any window.
- A big win's rings of light and flying chips stay on the felt at Igloo Hold'em, and run under the cards and buddies. At Igloo 21 the rings stay on the felt too.
- The first-start questions and every block of ice are drawn in neon blocks, no more old sticker art.
- The first-start questions and the three blocks of ice stand in the middle and grow with a big window.
- At the smallest size, the lantern note, the bell's count and the shell total in the game room keep clear of their neighbours.
- Clicking your shells no longer pushes what stands beside the number.
- Help keeps its lifebuoy beside it in small windows.
- No leftover lines under the games in the game room.
- On your buddy's card, the buy key stays, dimmed, when your shells don't reach far.
- Mr. Walrus's lantern note and the emote tip glow like every other tip.
- On the Minecraft page, the button under a failed download is no longer cut off in the smallest window.
- Brick by Brick writes every large price the same short way, such as 13M, and says it right when one friend lives in the Guest igloo.
- When you lose three in a row at Igloo 21, Mr. Walrus now has a word about it half the time.
- Ellie and Hunter: two of their little back-and-forths at home could never be heard. They can now.
- Each pair of Mittens in Brick by Brick adds at least one shell a tap, for a young buddy too.
- Mr. Walrus's tour points more clearly: the Pantry keeps its tabs and your shells on screen, and no pointer lies over a key's letter or the bricks.
- The questions before your egg hatches: the sun and moon no longer cover an hour's name, and the tilted cards keep apart.
- Plinko's Auto key says Stop while it drops and Waiting at your floor.
- The Minecraft sign that lights up after your buddy hatches always says something: how long the download takes, that it looks for the list, or Try again.
- On its sign a buddy shows its whole head: a hare's hanging ear, wide horns, and both of a crab's claws.
- **Igloo Hold'em:** a win counts up on the felt before it flies to your chips, as at Igloo 21, and friends meet at the same table between games.
- **Igloo Hold'em alone against buddies** is open from the first day. Levels still thaw on day four.
- **Brick by Brick:** the crew works the whole day while Banada is closed, up from 12 hours. Long nights still adds two more each.
- Holding or pointing at a chip, a crate, a treat or anything else you can pick up shows the hand, not Windows' four arrows.
- At the two loudest volume settings a huge win could crackle. It stays clean now.
- A buddy could go missing after the window was resized; it stays now.
- A buddy's ribbon aura no longer ends in a straight edge beside its face.
- On Home, what your buddy says no longer lies over a name, a sign or a face.
- On Home, names no longer cover the weather vane, the chimney or the star on a roof.
- **Voices that had nowhere to play now do:** Ellie Mae pipes up at treat time and over a spring she has found, and Mr. Walrus has a few more things to say at his tables and when your buddy levels up.
- **Mr. Walrus talks about your fold:** at Hold'em his words about folding now come when you fold, not when a buddy does.
- **Mr. Walrus keeps his accent:** some of his table and tour lines are new takes. Two short tour moments are words only for now.
- **Folded sidebar:** the small buttons no longer all say "Help". They are four pictures, each with its own name when you point at it.
- The sharp crack in Igloo 21's room sound and in the campfire on Home is gone. The rest of the fire sounds as it did.
- The chips that burst out on a blackjack at Igloo 21 fly every way now, not in two clumps.
- Igloo 21: your chip stack keeps off the left hand's cards, split or not, and closes up round the side bet's name.
- Igloo 21 with friends: in a tall window, the cards of the friends beside you no longer lie over the next one's bet.
- Igloo 21 with friends: the sign saying how it ended stands beside Mr. Walrus, no longer over your cards.
- Igloo 21: on an odd bet, a blackjack, giving up and insurance pay the half chip too, instead of rounding it away. The friends' table does too, with friends on an older app paid as before.
- Igloo 21: in your chip stack a tall pile no longer stands in front of a short one and hides it, and among friends no pile is left on its own far from the rest.
- Igloo 21: a two-number total no longer covers the card it sits on, and a long name at the friends' table stays off the rim.
- Igloo 21: in a tall window the tabs at the top use their short names rather than run into Mr. Walrus's window.
- Igloo 21: your own chip stack stays on the felt round the table's curved corners.
- Igloo 21: the colours in your chip stack are mixed instead of lying in rows.
- Igloo 21: the key letters on Hit, Stand, Double, Split, Surrender and insurance sit on the button's corner.
- Igloo 21: with a pair dealt, Double, Split and Surrender no longer cover the key letters on Hit and Stand.
- Igloo 21: your chip stack and its fire no longer cover the side bet names.
- Igloo 21: each new round the number keys start on the middle hand again.
- Igloo 21: "at the top" stays on its key in small windows, and Restack is written over the fire.
- Igloo 21: you can bet the left or right hand first, or alone.
- Igloo 21 friends' table: your buddy, its words and the React button keep clear of the rim and of the friend beside you.
- Igloo 21: in some window sizes the discard pile, the card box, the rules and the friends' totals no longer lie over each other, and Bounty stays inside its arc.
- Igloo 21: your buddy and the friends' words stay off the table's rim, and the room's lines no longer cross the friends' felt.
- Hats, glasses, scarves and bows sit properly on the megalodon, crab, narwhal, mammoth, griffin and puffin.
- Your player card shows what you bought at the Snow Market.
- Your buddy at Igloo 21 and a visitor on the buddy page open their player card when clicked.
- A picked-up buddy dangles and kicks, and you can pick yours up on the player card, the buddy page and at Igloo 21 too.
- Buddies cast a shadow you can see: a longer one on Home, and a soft one on the player card and at Igloo 21.
- The snowball, snow angel, ice carving and spyglass are drawn properly instead of as outlines.
- A speech bubble's pointer is no longer crossed by the bubble's own edge, and never runs across the words.
- A tilting buddy's paws no longer dip through the snow it stands on, and no "Pet" tip hangs over one you're carrying.

## [0.130.0] - 2026-12-24

<!-- release: big -->

### Changed
- Igloo 21: after a hand the cards turn face down, slide together and go to a discard pile instead of vanishing. Space on a result hurries it all and puts the same bet back, so you can keep playing by tapping Space.
- **Brick by Brick looks new:** everything fits one window, with keys for every buy and questions as cards over the ice.
  Every click knocks a brick out of the cube, and the loose ones can be stacked, thrown and juggled.
  Hunter sits on his half-built wall and watches the work; his paw marks what pays for itself fastest.

### Added
- **Igloo 21 without the mouse:** press a chip's number again to bet it, Shift, Ctrl or Alt with a number drops it on a side bet, and the left and right arrows move between your hands. Space stands too, once you have let it rest.
- **Igloo 21 has its own song when you play alone.** It never ends, a drum and ice notes join in as you put more down, and everything goes quiet when he turns a card that matters. Your Table music setting and volume work for it.
- **Wins count up** at Igloo 21 when you play alone, a note higher with every chip. A big one trembles, a huge one burns, and Space or a click skips to the end.
- **A slow turn:** when you play alone with three top bets riding, Mr. Walrus turns his hidden card slowly.
- **Rare hands:** when you play alone, twelve ways to win have a name, such as Good Catch for three sevens, and a little book keeps the ones you found. They bring no shells.
- **Emotes at Igloo 21:** right-click your buddy at the solo table for a wheel of eight moves, from a fist pump to a spin and a bow. Click one, or hold, slide and let go.

### Changed
- **New level badges:** a neon face for every prestige, in a square frame that gets richer the further you go and lights up at levels 10, 25 and 50. After the last prestige, what's in the envelope has a badge of its own.
- The game room is down to Igloo 21, Igloo Hold'em and Brick by Brick. The other games are put away for
  more work; your trophies and saves are kept.
- **One player card everywhere:** click your buddy on Home and you get the same card as for a friend, with Pet, Shh,
  Change name, Hats, How we met and All about under it. The old pop-up is gone.
- The card also opens from the boards, a friend's buddy visiting you, the friends' tables and Game Night.
- **New icons:** a neon block for each app, in its own colour. Banada is blue with an igloo, Banada Admin purple with a lookout tower, Banada Panel orange with a server.
  It stands in the corner of each window too.

### Fixed
- The results line above the Igloo 21 table shows your last five and no longer runs into "You win" or "You lose".
- A single chip and small piles sit in the middle of their ring again at Igloo 21.
- E answers Mr. Walrus's insurance question again. "No thanks" is on S, so a Space pressed in a hurry can't answer for you.
- **Mr. Walrus at Igloo 21 only speaks in words:** his old made-up noises at the table are gone.
- Someone just starting out bets 5, 10 and 25 shells at Igloo 21: a village's earnings no longer set chips the purse can't pay for, at your own table or in games with friends.
- Mr. Walrus's face-down card is no longer dealt a second time after he peeks at it.
- Chips flipped off your side stack at Igloo 21 can be kept in the air, the same as your bet, with the count from three.
- **Nobody talks over anybody:** on the tour Mr. Walrus waits for your buddy to finish, and his words appear when he speaks.
- **Your chip area at Igloo 21** no longer shows two overlapping boxes. Its edge only glows where a chip runs into it.
- **Mr. Walrus's long lines** no longer cover the card box in smaller windows.
- Banada could stay running unseen after closing, so it wouldn't open again and an update could fail. Closing now always ends it, and opening it takes over from a leftover.

## [0.120.0] - 2026-12-24

<!-- release: big -->

### Changed
- **Mr. Walrus talks in his own lettering,** the same as Ask Mr. Walrus, wherever he speaks.
- **New chips at Igloo 21:** cut ice with a ribbon of northern lights, a sign for each value and a clear ice 1K.
- **Igloo 21's betting screen has room:** the chips stand clear of the bets and the outer hands spread out.
- The table starts each round empty, and a big **Repeat** puts back every hand and side bet of the last one.
- Each of your hands has its own top bet, and a chip that can't go somewhere says why.
- A click anywhere else puts your chip down, and the Deal button just says Deal and the amount.

### Added
- **Your chips catch fire** at Igloo 21: neon, lightning and black fire the more you put down, gold fire and northern
  lights on a winning streak. Its switch is in Settings, under Movement.
- **Your own stack at Igloo 21:** your shells stand on the felt as chips. Pick them up, drag them, stack them, spill them, and Restack when you're done.
- Toss your bet while a hand is on and hit the chips in the air to keep them up.
- A blackjack bursts into chips, and what you win flies home to your stack.
- **Chip sets** for Igloo 21 in the Snow Market, under Chips: one to match each deck but Under the
  Kraken, each bought on its own for the deck's price. Each has its own big chip, and they all glow,
  glint or flicker a little.
- **A Tactical deck**: matte black with chevrons.
- **A Games tab** beside Brick by Brick, straight to Mr. Walrus's game room.
- **Bigger bets when you're rich:** the top bet at Igloo 21 is an hour of your village's work or about 5% of the shells
  you hold, whichever is more. The chips change between rounds, in clear steps.
- **A little extra for playing by the book:** at Igloo 21, your first 60 hands a day where every move is by
  the book each pay a few shells, whatever you bet. It grows with the days you play. The cards stay the same.
- **That's me for tonight:** after ten hands or more at Igloo 21, getting up shows a small card with your
  hands played, your best hand and how often you played by the book. Any click closes it.
- **Mr. Walrus reacts** at Igloo 21: a chuckle, a laugh, a hum or a grumble at how your hand goes.
- **The igloo sounds like one:** faint wind and a crackling fire at Igloo 21, with its own switch.
- **Table music:** quiet music by Kevin MacLeod at Igloo 21 and Hold'em, with its own volume and switch.
  It stops while anything else plays.
- **Button clicks:** a soft keyboard tap on Banada's buttons, with its own switch under Settings > Sound.
- **New tooltips** everywhere: glowing cards in the colour of what they explain, and a shared card for
  side bets that shows each winning hand as little cards.
- **A new card box** at Igloo 21 that empties as you play. When it runs low a penguin in a bow tie swaps it,
  and Deal waits five seconds while the cards are reshuffled. Your chips can go down meanwhile.

## [0.110.0] - 2026-12-24

<!-- release: big -->

### Added
- **Seven card decks** in the Snow Market, under Cards: Campfire Nights, 8-Bit, Under the Kraken, Night
  Drive, Dragon Keep, High Roller and Buddy Court, where your own buddy is the Jack, Queen and King. Your
  deck is used in Igloo 21 and Hold'em, and friends at your table see it.
- **Your buddy really dances:** head bops, stomps, heel taps, paws over the eyes and a spin, to the beat of
  the music this PC plays. Banada listens to the sound to find the beat; nothing is saved or sent. The
  "Dances to my music" switch in Settings turns it off.
- **Drag your chips** at Igloo 21: from the rack onto your bet or a side bet, or a bet off the table. A
  right click takes the top chip back. Picking chips up and putting them down has the table's chip sounds.
- The rack has five chips now. A click picks a chip up, and a click on the picked one puts it down, so you
  can look through them.
- The chips are redrawn: the squares run straight down the sides and stacks sit flush.
- The "By the book" line shows when you're losing (three hands in a row, until your next win) and for your
  first ten hands. Under Rules you can have it always or never.
- **Games and buttons have some weight:** buttons give under a press and spring back, cards and chips wind
  up before they fly, and a capture, an all-in or a big win lands with a tiny freeze and a shake. All of it
  is still with Windows' animations off or Graphics on Potato.
- **Every buddy is redrawn, and so is Mr. Walrus:** the same characters with ink lines and painted fur, at
  every age. Their faces act, their eyes follow you, and scarves and capes hang like cloth.
- **Your buddy feels your mouse:** stroke its head and it leans into your hand, poke it and it
  wobbles, and on Home you can pick it up. Let go, and it drops and walks back to its place.
- **Everything matches the new buddies:** hats and things to wear, the shop, village things, trophies
  and game pictures are painted in the same style, and so are Pip, Nana Moss, Isla, Ellie and Hunter.
- **The village on Home moves:** near things shift more than far ones as your mouse moves, snow falls and
  settles on roofs and buddies, and sparks bounce off your campfire. Graphics on Potato keeps it still.
- **Buddies on Home are lit by what's around them:** the fire, lamps, sun or moon light them and they cast
  real shadows. On High end they also shade themselves. Potato stays as before.
- **Real ice:** light moves inside igloos, ice blocks and other ice things, with a warm glow where a
  fire is inside. Graphics on Potato goes without. A PC that can't keep up on Medium drops the light and
  shadows by itself.
- **Your weather in your village:** type your town under Settings > Look and Home shows its weather and
  time of day. It's off until you do.
- **The card tables have sound:** cards sliding and turning and real chips at Igloo 21 and Hold'em. Settings
  has a volume slider and an off switch.
- **The village has sound:** wind, the campfire while it is out, and your buddy's steps in the snow, with
  a volume slider and an off switch in Settings.
- **The buddies have voices:** short made-up words when your buddy, Ellie or Mr. Walrus speaks, and a rare
  remark from Hunter. Settings has a volume slider and off switches.
- Banada Admin's "Tell everyone" can also reach Discord and players in Minecraft.
- On Banada Admin's Server page: heal a player, see their health, level and deaths, start again with more
  memory after a crash that ran out of it, see what changed around each backup, and hear when the mods are
  ready for a new Minecraft.
- Banada Admin says the likely reason for a friend's report when the facts show one.
- Banada Admin's Release page lists the last versions and what each brought, and marks which one your friends
  have and which only your own PCs have.
- A friend's card in Banada Admin says how long they have played on your Minecraft server, once their
  Minecraft name is known.
- "Add a song" on Banada Admin's Bot page: type a name and Banada Bot plays it in the voice channel you are in.
- **The tour shows you where to click:** what Mr. Walrus asks for glows neon green with a big arrow on it,
  and the arrow follows as you go.

### Changed
- **Banada Admin is redrawn, every page, to look like Banada itself.** Eight pages instead of ten, with
  what gets used most first: Today, Release, Friends, Buddies, Server, Packs, Bot and Setup. It fits any
  window, from small to ultrawide.
- In Banada Admin, Today is the village: the lighthouse is the site, the snow fort the Minecraft server, and
  friends stand where they are. Under it is what needs doing, with a button for each.
- Banada Admin's "Who gets in" is one place: open for only me, friends or anyone, who is asking, own PCs,
  codes and who is blocked.
- Restarting the Minecraft server from Banada Admin asks first, and can warn players and back up.
- **Calmer auras:** your aura is now one thing: a little light that circles your buddy, a rune ring in
  the snow or a band of northern light, in your colours. It stays faint until you win, level up or give
  your buddy a pat or a treat, and then it flares.
- Hats, glasses and scarves fit every kind of buddy at every age.

### Fixed
- No buddy slows Banada down any more: the graphics card now draws every one, with or without an aura.
- **Hold'em:** coming straight back to the table no longer leaves your seat away and playing itself.
- **Big and tall windows are used better:** tall ones show the pantry, levels, story, Snow Market and other
  pages in a larger layout that runs down the window, the PC tools and Activity are bigger on big screens,
  and the bow tie no longer sits alone on a second shelf.
- In Banada Admin, an error now stays on screen until you press OK or something newer is said.
- Banada Admin finds everyone who is waiting to come in, including a member who hasn't signed in, and the
  counts agree on every page. Blocking someone names who else would be shut out, and says if it didn't work.
- Banada Admin offers "Pick a buddy" and "Leave them out" for everyone again, and asks before signing
  someone out of several PCs.
- On Banada Admin's Server page you can type a number past the end of a slider, kick a player straight
  from the list, and see why Start is greyed. Today shows a planned restart too, with a button to cancel it.
- The backup made by a restart no longer pushes out Banada Admin's older scheduled backups.
- Small fixes in Banada Admin: pop-up buttons stay in view in a small window, checking the bot's link saves
  it first, and you can copy finished inbox items and a whole log.

## [0.100.0] - 2026-12-24

<!-- release: big -->
<!-- release: 0.100.0 -->

### Added
- **Settings has a new look:** sections down the side, a box to find any setting, and a picture that shows
  what your choices do.
- **A new table for Igloo 21:** a full table with Mr. Walrus dealing. Pick a chip, put it on your spot
  and watch your chips fly and stack.
- Alone, you can play up to three hands at once. They share the most you may bet.
- A quiet "By the book" line tells you the best move, alone and at the friends' table. You can switch
  it off under Rules.
- The friends' table and the hands of the day have the new table too.
- **Hands of the day has a new look:** ten pairs waiting on the table with your friends round it, a
  board with everybody's ten hands side by side (click one to see what each of you did), and a line on
  Home that says who has played.
- Banada now looks over your PC by itself once a day, never during a game. If something matters, like a
  disk filling up, it says so on Home. It only looks: nothing is changed or deleted.
- **A new Buddies page in Banada Admin,** drawn like Banada itself: everyone at the left, one big card with
  the live buddy, and everything you can change beside it. You try things on first and send them together.
- On that page the owner can wear any animal or rank just for show. Their real buddy, level and shells stay
  as they are.
- Banada Admin's pretend friend stands in the same list with the same choices, so you can pick their buddy,
  name and rank before Banada opens instead of hatching one.

### Changed
- **Your buddy's story is a comic strip now:** each part you've heard is four moving pictures, with a button to play it.
- **The About page** shows your buddy acting out its six moods. Click one to see its move.
- **The Boards are a podium** with your friends' buddies standing on it.
- **Levels are a mountain:** your buddy climbs from camp to camp, one for each rank. Click a camp to see its badge.
- **Fair games** shows the odds as 100 hands. Dealing thousands yourself and how the cards are dealt have pages of their own.
- **The Pantry is one kitchen:** drag a treat to your buddy, or press Feed.
- **The Snow Market has shelves,** and your buddy tries on what you click. The village's things are in five small groups.
- Movies & shows, Downloads, Send files and Activity have a new look: a poster wall with the picked title beside it,
  one card for the files you choose, and your buddy walking along while things load.
- Check my PC, Disk space and WinUtil have a new look: what needs a look comes first, each drive shows
  what fills it, and the three are one click apart.
- Buying many levels at once asks first when it takes more than half your shells, and says what is left.
- The main button looks the same on every page: filled coral.
- The bar at the top of your buddy's pages has Brick by Brick, the Pantry and the Snow Market, with their names
  in the smallest window too. Your buddy and the game room have their own signs at the left.
- The lifebuoy at the bottom left says "Help" now.
- Game hours has a new look: your hours in big, a bar for each month you can click to see its games, and buttons at the top to get to the other PC tools.
- **Kings of the Ice has a new table:** a board of ice with the other buddy in the igloo doorway behind it,
  yours beside it, and the seldom-used things under More. The menu steps aside while you play.
- **Whiteout has a new table:** its own cards, igloo doorways with a weather for each colour, on the big
  table with the storm growing in the doorway behind it. The menu steps aside while you play.
- **The sidebar is a signpost now.** Seven signs with pictures: Home, your buddy, Games, Minecraft, Mods, Files and
  Movies. Your buddy stands in the snow at the bottom, unless it is on the page already. On Home the village runs on behind it.
- Games have their own sign. Downloads and Send files share one, called Files, with a switch between them.
- Activity is a small bell at the bottom, beside Request help and Settings. It counts what is new.
- WinUtil and Game hours moved to Settings, under "This PC".
- **A new Mods page:** your games on the left, each game's mods as crates on shelves, and a toolbox
  you can drop a crate into (or press the button). An install shows its steps right there, and games
  from Steam get a Play button.
- **A new Minecraft page:** your pack is an island of blocks that builds itself while it downloads, with the
  friends who are playing standing on it, and one big button that gets, updates and plays.
- Check my PC and Disk space left the sidebar. Open them from Settings, under "This PC".
- A buddy also grows from winning a hand at Igloo 21, once a day. That takes the place of "Use a tool".
- The music player at the bottom is off until you tick it in Settings. Your buddy still dances.
- Fair games, the page with the odds, is now a link in the rules of Igloo 21 and Hold'em.
- King's Bounty at Igloo 21 pays more: 6 to 1 for any 20, 30 to 1 for a suited pair, and 500 to 1 for two
  star kings when Mr. Walrus has blackjack.
- Some games are put away for more work. Your scores, trophies and saves are kept.
- Igloo 21 for the pot stands next to Igloo 21 in Mr. Walrus's game room.
- The first time at Igloo Hold'em, your buddy shows you the rules at the table itself, in five steps.
  The list of best hands shows the cards that make each one.

### Removed
- The seven achievements for looking after your PC. If you won one, you keep it.
- The PC card, and the line about what you install or update.
- The "What do you want to share?" page. Your song and your game on Discord are still in Settings.
- Spotify Jam invites, and "Play in voice" on the music player. In Discord, Banada Bot's /play does the same.

### Fixed
- A round at the friends' Igloo 21 table that finished while the server couldn't be reached is settled when it answers again, whichever way it went. It is paid once, and you are told what was paid or taken.
- The button that buys as many levels as you can now shows its price in a small window too, and it's gone when it would only buy one.
- The card for your first million says you made it, not that you still have it.
- Your Collection counts the achievements you've won, instead of saying "nearest first" above them.
- Pressing Cancel while a pack is updating or being repaired now keeps the version you had, instead of
  removing it.
- If your igloo's save can't be read, Banada keeps it, brings back the last good copy and tells you,
  instead of quietly starting over. A save from a newer Banada no longer counts as damaged.
- A gift from Thomas arrives once, also with Banada open on two PCs.
- The hands of the day's shells are no longer lost when your PC couldn't save them at that moment.
- Chess for shells: your clock no longer runs while nobody is at the table.
- Igloo 21 for the pot: one slow player can't stretch everyone's wait any more.
- After a win your shell total no longer reads too high for a moment while it counts up.
- Your shells written as a number and a name ("1.070 million") now keep their width and roll as they
  count, so the icons beside them stay still.
- A long level line no longer runs into the unit's name on the profile card.

### Behind the scenes
- A file on the site that is locked or damaged (Game Night's book, the buddies, gifts, hands, visits,
  table dues) is never read as empty and written over; the page asks again instead.
- A mod settings file nested very deeply, or ending inside a comment, no longer crashes Banada Admin or
  Banada Panel.
- Gifts and visits are confirmed to the site only once they are saved on this PC.

## [0.70.0] - 2026-12-24

<!-- release: big -->

### Added
- Click your shells to read them as a number and a name (46.4 billion), and click again for every
  digit. Banada remembers which you picked. Brick by Brick's prices and income are always written
  this way.
- **Side bets at Igloo 21:** Perfect pairs, 21+3 and King's Bounty, beside your bet, solo and at the
  friends' table. Press one to raise it, again to take it off; hover for what it pays.
- Banada Admin has a Testing page: run the code tests, the economy year, the release script check and the screen pictures yourself, and open a pretend friend.
- **Arrange your place:** press Arrange on Home and drag your things to any free spot that is big enough,
  or click a thing and then a place. Drop one on another to swap them. "Your things" puts them out and away.

### Changed
- Split, Double and Surrender at Igloo 21 have their own colours, so they are not missed.
- The betting screen at Igloo 21 has room to breathe: your bet at the top, the chips in the middle
  and Deal at the bottom.
- The first time the lights come on for a new buddy, it is Home's own village that lights up, and Come in walks you into it.
- **Home is now one village.** With a buddy, your bear igloo, your friends' little igloos, the
  village's buildings and everything you have set out share one place that fills the page. Click a
  friend's igloo for their card. Each friend keeps their spot.
- **Everything you own can be out at once.** No more picking three from the Snow Market or two from the
  village. Six things from the owner's stall can stand on the ground, plus one in the sky. Friends see the two
  village things you put out last.
- **Play is the Minecraft sign** that hangs over the village, and what's new is in short lines under
  the greeting, each one clickable. So are updates, downloads and requests that
  wait. The row of buttons is gone, because everything on it is in the sidebar. Longer things, like the
  owner's message, are further down the page.
- **Brick by Brick fits your screen** like the other new pages: the same page at every size, calmer, and on a wide screen the middle gets the room.
- **A big pink neon cube** is what you tap now. It cracks as you go and bursts when the crew starts earning double.
- **Your village is a ring of light** round the cube: each building's part lights up when you build it, the next one glows amber, and your friends sit under it, ready to be waved at.

### Fixed
- Igloo 21 stays on "Place your bet" after a hand. It no longer jumps back to the result now and then.
- Settings boxes no longer sit on top of each other in small or zoomed windows.
- Home's lines under the greeting no longer run over your friends' names in small windows; what doesn't fit is further down the page.
- Trophy and keepsake words in your Collection no longer run into the hats below them.
- Achievement names in your Collection wrap onto a second line instead of being cut off.
- Buttons and tabs keep their words whole in small windows.
- The tabs on your buddy's Today page keep clear of the card beside them in small windows.
- The Levels card sits in the middle of a wide window.
- The Pantry's words about this week's feeding and its treat names fit in small windows.
- Polar Pulse's how-to-play words are no longer cut off in small windows.
- In the game room, the tag saying a friend is waiting sits with its game.

## [0.60.27] - 2026-12-23

### Changed
- **A calmer Igloo 21:** solo, the hands of the day and the friends' table have the same clean table, with big cards and totals, your buddy in one spot, and only one thing glowing at a time. A move you can't make isn't shown.
- The result stands in big words for a moment and then the table clears itself for the next bet. A click, Space or Enter clears it sooner.
- Placing a bet has its own screen: the amount in big numbers, the chips in the middle and one Deal button.
- At the friends' table the clock is a thin bar, and the four reactions are behind a React button under your buddy.
- **A calmer Igloo Hold'em:** smaller cards in the middle, your own hand in the centre with its name beside it, and the list of hands behind a "Best hands" button.
- **Every game in the game room works the same way:** point at one to see it on Mr. Walrus's table, click to pick it, then press Play or open a table. No game starts from one click any more.
- The neon sign over the table shows the name of the game you picked, in its own colour. With none picked it is Mr. Walrus's game room.
- Your shell count at the top right goes up all the time, on every page of your buddy and its games, and its digits roll smoothly one after the other.
- The walk on your buddy's page is calmer: only the next surprise is counted down to, and the tree and the snowman are gone.

### Fixed
- A bet no longer grows by itself when your chips become worth more. It stays as close as it can to the shells you bet last time, and only says "same as last time" when it is.
- The outline in the game room follows your pointer, so it always matches the game on the table.
- What your buddy grows into is hidden in the ice again until it gets there.
- Your buddy's card stands in front of the glowing line and the village things.
- In small windows the other Hold'em players' cards no longer cover their buddies.
- The game room no longer says "You need ... shells" under a bet you can afford. A chip that is too much says so when you point at it.
- A friend's open table you can't afford says once what you need, instead of the price twice in a row.

## [0.60.11] - 2026-12-23

### Changed
- **Calmer card tables:** Igloo 21 and Igloo Hold'em stop growing at a comfortable size, so a full screen has room to breathe. Every window shows the same table, only sized to fit, and on a wide screen the ice carries on to the edges.
- The Hold'em table no longer shows your treats, which can't be bet there, and hints on buttons only pop up when the button had no room for its words.

### Fixed
- The glow round big numbers is smooth again instead of blocky, and the shell counter's digits are no longer sliced while they roll.
- Mr. Walrus's speech bubble at the friends' table no longer covers how your evening is going.
- **Your buddy's page and the game room fit your screen:** the same page for everyone, sized to the window. Things are smaller and calmer at 1080p and on very wide screens, and a full-screen 1080p window no longer falls back to the small-window page.
- Zooming in or out with Ctrl and + or - now really makes your buddy's page and the game room bigger or smaller, and they scroll when they no longer fit.
- The game room scrolls to its end in a low window.
- Very wide windows have a wall of ice at the sides instead of empty space.
- Trophies no longer touch each other, and long names go on to a second line instead of being cut.
- The Story tab keeps its chapters and your buddy together in the middle, and the words on the About tab stay inside their cards.
- Your buddy's little head at the bottom of the menu no longer has a piece of wing beside it.

## [0.60.0] - 2026-12-23

<!-- release: big -->

### Added
- A simple first launch for someone new: one Minecraft sign with one button, four pictures for everything else, and Mr. Walrus with somebody stuck in a block of ice. The buddy, the village and the games come when you crack it. Settings has "Just the useful stuff" to put a buddy away on one PC.
- **Game hours:** Banada now keeps how long you play each game, by month and year, on a new "Game hours"
  page under Play. It counts Steam and Epic games, Minecraft, and full-screen games Windows knows about, while
  Banada is running. It stays on your PC, and a box on the page switches it off.

### Changed
- Your buddy's Story and About tabs, the game room's Boards and Thaw & Order now grow with the window.
- **Brick by Brick, redrawn:** bigger lists and buttons that grow with the window. Every row says what you get, what it costs and when you can have it, and Hunter points out what pays back fastest.
- **Buildings pay at once:** each one adds 10% to everything your village earns from the moment it stands, and keeps it through a Thaw. The one-off shell gift for building is gone.
- **Tools you can feel:** each pair of mittens makes taps half as strong again, and each ice pick makes the Flurry 20 seconds longer. Their prices now follow your village.
- **A new table at Igloo 21,** alone and in the hands of the day: the whole game on one screen with no scrolling, big buttons that say what each move does or costs, what your bet would win or lose before you deal, Undo and Max by the chips, and the rules one press away.
- **The friends' table at Igloo 21 has a new look**, the pot game too: your friends sit around Mr. Walrus,
  your cards and buttons are big at the bottom, and every button says what it does.
- **A new Igloo Hold'em table**, solo and with friends: it fills the page with the others along the top in the order they play, and you at the bottom. Every number says what it is, every move says what it costs, what each player did is written out, and the five cards that win are lit. "Give up" is now "Leave game".
- **A new player card:** a friend's card, and your own, is your buddy in its own neon frame with its level, a few
  numbers and the send buttons at the foot. FLIP turns it over to the rest. In a low window a
  friend's card lies down, so it stays easy to read.
- The buddy's places are one slim bar with your treats and every digit of your shells beside it. In a small window
  only the place you are on keeps its name.
- Installing Banada has nothing to press: run the setup, watch the bar, and Banada opens. It now puts an icon on the desktop too.
- Game hours and the bar of places fit small and very wide windows better: small print never gets too tiny to read.
- **Your buddy's page is redrawn** to use the whole window. Today shows its card, what is left to do today, the
  walk to its next age, what you are close to getting and who came to the door. Collection has its trophies,
  keepsakes, hats and achievements. "Not your animal? Try another" is now on About.
- On your buddy's page, achievements now have little pictures of their own and say in a short line what
  wins them. Only the buddy on its card wears its aura, and a buddy one day old has "1 day together".
- **A new game room:** every game stands on a shelf with what it is under its name. Pick one and it lands on
  Mr. Walrus's table with you at it, with your bet as chips under it. Open tables, Game night, the boards and
  Thaw & Order are beside it. Igloo 21, Hold'em, Polar Pulse and Snow Run open with one click. On a small
  window a game's options open with an Options button.

### Fixed
- Mr. Walrus's game room: the column with Game night, the tables and the picked game no longer runs off the right edge of the window.
- Game tables stand in the middle of the page, over their buttons, and grow with the window: Igloo 21, Hold'em, chess, the game room's boards and Snow Run.
- **Polar Pulse and Snow Run keep how far you got** if you close Banada, it updates or it crashes in the
  middle of a run. In Snow Run, leaving the page now counts the slide too.

## [0.52.0] - 2026-12-22

### Added
- Banada Admin can switch off the 1 million limit on a gift of shells (Buddies > Give or take > No limit on
  shells), and takes big amounts in Banada's number words. A friend needs this Banada to get all of it.
- **New numbers:** the first time your shells reach a million, a billion and so on, the word fills the screen.
- **Friends' villages:** a friend's card says what their Brick by Brick village has.
- **Collect from Home:** when your crew has been busy while you were out, Home says so.
- **The last upgrade:** Mr. Walrus has something for whoever buys every one of his upgrades.
- **Play friends for your own time:** a buy-in at Hold'em or in the game room is now a coffee (10 minutes), an evening (1 hour) or a day's work (4 hours) of your own village, winnings stop at a daily limit, and after that it is for the trophy.
- **Bigger bets at Igloo 21:** against Mr. Walrus the top bet now grows with your village, up to one hour of its
  work, and the chips grow with it. With little or no village it stays 5 to 200 shells. Needs the new site server.
- When a new game opens in the game room, Home tells you until you've been to look.

### Fixed

- Banada no longer closes when you open your buddy's page at some display scales, such as 125%.
- Starting your buddy over no longer closes Polar Pulse, the levels or the Snow Market if you had a buddy before.
- The Snow Market's tile is there before it opens, and says that it opens when your buddy has grown.
- Raising a building together: a share is now described as 24 hours of your village's work, not a day.

### Behind the scenes

- Banada Admin can open a pretend friend (Today > Only me): the installed Banada as somebody's very first start, with
  the name, role and approval you pick, against a pretend site on your PC. It starts from zero every time.

### Changed
- **Every digit of your shells:** your total is written out in full, never rounded, with the number's name small
  under it. A very long one gets smaller, then wraps.

## [0.51.0] - 2026-12-22

### Added
- **Raise something together:** one building at a time, raised by the whole group with no deadline: Isla's
  lighthouse, the long table or the old harbour. A share costs a day of your own village's income, ten at most
  each. Home shows how far it is and who gave. It then stands in everyone's village, and givers keep a keepsake.
- Banada Admin: **let people or a Discord role into a closed game.** "Sync everyone" takes all of that back again.
  Needs the new site server.
- **A helper in Discord:** someone the owner picks can let a waiting friend in and restart the Minecraft server,
  nothing else. The restart is off until "Restart from Discord" is turned on on the Server page, and players get a
  minute's warning.

### Changed

- **Levels:** the first levels of every climb cost much less, so a prestige is no longer followed by a long wait. The
  last ones cost more.
- **Brick by Brick:** the crew works 12 hours after you leave, up from 8. Long nights still adds two more each.

### Fixed

- Playing for shells: a buy-in that was handed back while the site was away, and then turned out to be lost, is now
  paid from the next shells you earn. Before, spending it first made it free.

### Behind the scenes
- Banada Admin: Friends > People lists everyone in your Discord server, with who is not on Banada, how often and how
  recently the others use it, and a message you can copy to any one of them.
- Release notes are no longer cut off at "Mr.".
- Holding a block of ice with the mouse now thaws it, so a new buddy can be chosen without the keyboard.

## [0.50.0] - 2026-12-22

<!-- release: 0.50.0 -->

### Added

- **Copy a result:** copy a Thaw & Order ruling, a game room result or a Hold'em result and paste it wherever you like.
- **Tonight at Igloo 21:** the table says how many shells you're up or down today.
- **Welcome back:** after two weeks or more away, Home sums up what came in, in one place.
- **Brick by Brick head start:** the first time you open it, Mr. Walrus leaves you a snowman and a small pile of
  shells.
- **Brick by Brick goals:** a "Next" line at the top says what is coming and how long it takes, and after time away
  you see what your haul can buy. Collect takes you to it.
- Banada Admin: **open games one at a time.** Friends > People has a tick box for each game in Mr. Walrus's game
  room, and names the testers who play the closed ones ahead. Needs the new site server.
- **Credits:** Settings has a new Credits tab with the four who made Banada, and the font licences.
- **Mr. Walrus's tour:** a new buddy's friend is shown round in four short steps: a treat, a few bricks, a hand
  of Igloo 21, and where the Minecraft mods and help are. It can be skipped, carries on where it was left, pays
  100 shells once, and is in Settings > General > Show me around for everyone else.
- **Legend badges:** your level now has a badge of its own: a beast for every prestige, in a frame that goes from
  cracked ice to iron, steel and burning gold as you climb.
- **Ranks:** buddies have military ranks, by the kind of animal and the level. Where there is room, a friend's
  buddy wears it before its name, and the Levels page shows yours and the next one.
- **After the last prestige:** something waits after the last prestige.
- **Buddies fidget:** the fox, hare, lynx, polar bear, reindeer, sabertooth, mammoth, frost dragon, Fenrir,
  Cerberus and griffin now and then look around, stretch and yawn, scratch or groom, shift their weight and
  sniff the snow, at every age.
- **Mr. Walrus and the water buddies fidget too:** Mr. Walrus, Nana Moss, Pip, Isla, the seal, narwhal,
  megalodon, Loch Ness monster, snow crab, kraken and young sea otter.
- **The two-legged buddies and birds fidget too:** the penguin, puffin, owl, phoenix, T. rex, yeti, alien,
  minotaur, gremlin, Mothman, sloth, and the grown-up hare and sea otter.
- **Server panel, players:** everyone is on one list, so no name is typed twice. One press brings them to you,
  saves, freezes, kicks or bans them, plus fun buttons and a search of every server command.
- **Music buttons on the taskbar:** point at Banada on the taskbar and its preview has Previous, Play or Pause
  and Next for what is playing. They go with the "Show the music player" switch in Settings.
- **The foreman:** Hunter sits on the half-built wall at Brick by Brick, watching you work. He says nothing.
- **A story:** your buddy has something to tell you. It comes out in five parts, about a week apart, said a few
  lines at a time on Home. What you have heard is kept on your buddy's page.
- **Around the village:** Mr. Walrus drops a hint now and then at his tables, and Nana Moss in the Pantry and Pip
  at the Snow Market have something to say when you walk in.
- **The keeper:** meet Ellie Mae, on Home. She walks the lanterns in the evening and at night and sleeps by day.
  Give her a belly rub. Everybody has a different name for her.
- **The foreman:** Brick by Brick has a foreman. He sits on the wall, says nothing, and everybody works harder.
- Banada Admin: **Update everyone.** The Minecraft page shows Prism, your server and your friends side by side, and
  one button brings them up to what is in Prism.
- Banada Admin: before an update takes mods off the server, the world is backed up.
- Banada Admin: Start and Restart on the Server page ask first when friends don't have the mods the server has.
- Banada Admin: the Minecraft page lists the settings that are different on the server.
- Banada Admin and Banada Panel: the server isn't started (or changed by an update) while it is already running
  somewhere else, such as from start.bat.
- **Graphics:** a new choice in Settings: Potato, Medium or High end. Medium is 60 frames a second, High end is
  everything your screen can show. Animations keep going when you click away, or tick the box to pause them.

### Changed

- **Brick by Brick is open from the first day** for a new buddy.
- Things and places are now little 3D stickers: the igloos, your village, Brick by Brick, the Snow Market, food, trophies and the game pictures.
- **Auras in 3D:** your buddy's aura is now solid like your buddy: fire with sparks, waves over the ground, lightning or a
  blizzard, going round behind it and in front of it. Everyone keeps the aura and colours they have.
- **Mr. Walrus is Banada's icon now**, as a shiny 3D sticker: on the taskbar, the desktop shortcut and the installer.
- **Banada Admin and Banada Panel have a new layout.** Open columns that fill a wide screen, a glowing outline only
  on what matters most, bigger on big screens, and a Compact switch. Buddies shows your friend's buddy big and
  moving, Mods & files opens a pack beside its list, and the Server page shows whether it runs on every tab.
- The rest of Banada has the new look: pages use two columns on a wide screen, corners are softly rounded, and buttons have more room around them.
- Your shell total rolls like a counter: it climbs as shells come in and rolls down when you spend.
- Banada Admin: pages rise in as you open them, buttons hop when pressed, and finished jobs fade in.
- Banada Admin: the Server page's **Pack sync** tab is gone. The pack moves in one place, the Minecraft page, and
  your server goes with the pack you linked with it.
- Banada Admin: **Push to client pack** is now **Copy to Prism**. The file goes to friends with the next update.
- Banada Admin: "Leave alone" is now "Only me", and mods that only work in players' games are no longer offered
  for the server.
- Banada Admin: packs linked to Prism no longer offer "Import a zip…".
- **Brick by Brick:** Mr. Walrus's ledger is now "Double your shells, forever", with the price in its own box and a Buy button.
- **Brick by Brick:** "Today's order" is now "Daily bonus" and says it fills itself. The Thaw says plainly what you lose and keep.
- **Igloo 21:** the house rules are one short line each, not one long paragraph.
- **Smooth buddies:** your graphics card draws the buddies, Mr. Walrus and Ellie Mae now, five times as smoothly or more.
  One move flows into the next, and a buddy that just stands there looks around, blinks and sways its tail.
- **Mr. Walrus at his tables:** he deals the cards, counts the chips, groans when you beat him and tips his visor to a
  blackjack.
- **The icon by the clock:** its explanation says what the amber dot means and how to find the icon.
- **Plainer words** around the app: the Pantry's treat jar, Polar Pulse's checkpoints, Settings, the Snow Market and more.
- **Buddy and games pages:** your level is now beside your buddy's traits, with a button to level up. Igloo 21,
  Hold'em, chess, Polar Pulse and Snow Run are at the top of Mr. Walrus's game room, and Brick by Brick's tile has
  Hunter as its foreman. The story has its own tab.
- **Less scrolling:** Banada opens bigger where your screen allows, remembers the size you make it, and uses the
  room of a wide screen.
- **Friends' cards** are full profiles now: a big buddy that waves, their level, what they're up to,
  trophies, achievements and best games. The PC is one line you can open.

### Fixed

- Igloo 21 no longer cheers a split or double that lost shells overall.
- Thaw & Order leaves a friend alone for their first five games at a table.
- The village boards list Richest igloo last.
- When Windows won't let Banada save your shells for a moment, it now tries again instead of waiting for the next change.
- Names no longer print backwards when a Discord name carries a hidden mark, and emoji show in colour instead of empty boxes.
- Banada Admin: test copies can be hidden from your lists (Friends > PCs), Today's list shows only friends, and the
  Minecraft pack line no longer runs under its buttons.
- Updating no longer moves your desktop shortcuts, drops taskbar pins or brings back a shortcut you deleted.
- Test copies no longer leave their own entry in Windows' taskbar settings.

### Behind the scenes

- Banada Bot can answer a friend as their buddy when they mention it. Off until the owner turns it on in Discord.

## [0.45.0] - 2026-12-22

<!-- release: big -->
<!-- release: 0.45.0 -->
### Added
- **Finishes:** the things by your igloo and in your village can be made Frosted, Copper, Silver, Gold, Ember,
  Midnight, Aurora and Banadium, one after the other, each at a far bigger price. Each one counts for the Collector.
- **New on the stall:** new things made for the group turn up in the Snow Market without an app update. Buy them
  with shells and stand up to three by your igloo, one of them in the sky. Some of them sway, hop, spin, flicker or
  drift. Needs the new site server.
- **Fair shoes:** at Igloo 21's friends' table the shuffle is sealed before anyone bets, and after the round
  your PC checks that the cards dealt are that shuffle's. Needs the new site server.
- **Fair games:** a new page in Mr. Walrus's game room shows the real odds of Igloo 21 and Hold'em beside what
  20 million simulated hands gave and what you got yourself, and lets your own PC deal up to a million hands.
- **The Walrus's Cut:** a property game round the frozen lake for 2 to 6, under Game Night. Claim spots, build igloos and
  lodges, and shout HEY! when Mr. Walrus counts you short. Play it against buddies or with friends, for fun or for shells.
- **Your buddy in 3D:** every buddy is a real character now, with its own shape at every age and moves of its own.
  It breathes, sleeps, waves, shivers and does the one thing only its kind does. Hats, scarves and crowns are 3D too,
  and Mr. Walrus has a face for every hand. The chess pieces are the buddies as well. Your buddy looks the same on the desktop, in the tray and on your postcard.
- **The small games talk back:** buddy chatter and tells at every table, **Play again**, and Mr. Walrus rules on the worst moments.
- **Kings of the Ice:** chess with your buddy as your king, on the Game Night page. Play a friend, or play against the
  buddies any time (go easy, their own game, try hard, or take on Mr. Walrus). Click a piece or drag it, watch each
  one make its own move when it captures, and switch to plain chess pieces if you like them better. A live game between friends can be played for shells.
- **Chess helpers:** against the buddies (not Mr. Walrus) you can be warned before giving a piece away, take moves back,
  ask what your buddy would move and see how the pieces go; live games with friends can be carried on later, by post.
- **Three shapes in the ice:** a new buddy is picked by pressing and holding one until it thaws.
- After a buddy reset, your old buddy lives on in your village.
- **Trophies and Thaw & Order:** a trophy shelf for every buddy (the newest one carried on Home), boards for every
  game, and Mr. Walrus's rulings on who did what to whom. News of friends who played your buddy while you were out,
  and a switch, "Friends hear about my games".
- **Game Night:** pick an evening and the Banada bot posts it in Discord. Everyone's buddies gather round one table,
  you vote on Igloo Hold'em or Igloo 21, and the winner's buddy wears the Night Crown until the next one. Turning up
  and playing earns shells, and so does your first game against the buddies each day. Needs the new site server and bot.
- **Play friends for shells:** some tables in the game room can have a buy-in of 25, 50 or 100
  shells and the winners take the pot. Needs the new site server.
- **Igloo 21 for the pot:** ten rounds against Mr. Walrus with the same bet for everyone; whoever ends furthest
  ahead takes the shells the table put in. Find it in Mr. Walrus's game room, or from the friends' table.
- **Levels:** a new page where shells buy levels, with prestige and an emblem that grows with it. It's for showing off.
- Friends' levels show beside their names, and Boards has three new ones: richest igloo, highest level and collector.
- Brick by Brick: **Mr. Walrus's ledger** doubles what the village earns, page by page, and you can hire 10, up to the
  next doubling or as many as you can pay for at once.

### Changed
- **Brick by Brick earns shells;** your bricks became shells one for one. The crew doubles its work as it grows, and
  Night by Night the landmarks cost much more.
- **Bigger payouts:** what Mr. Walrus pays for the day, the games and growing up now grows with your village, and is
  never less than before. Clearing a Night again in Polar Pulse pays five times a day.
- Buddies grow up sooner: Fledgling in the first week, Grown in about a month (three weeks if you do a lot), Elder
  after half a year of days.
- Banada can now count shells far past four billion.
- **Mr. Walrus's help can't buy a seat** among friends, on any day, until those shells are spent.
- The games menu is a row of picture tiles. Igloo 21, Igloo Hold'em and the table games are in Mr. Walrus's game room.
- Polar Pulse: **Ride** and **Practice** are over the Night cards, in sight without scrolling.
- The Snow Run and Pantry pages are titled by their names, like the other pages.
- Tabs are filled boxes everywhere, in the Snow Market and Banada Panel too.
- Your buddy's page has a line of its own in the sidebar, right under Home.
- Home has a slim **Play** bar right under the bear, above your friends' village.

### Fixed
- Links such as "Its source code" and the WinUtil app pages now open in your browser.
- In the smallest window, **Request help** no longer covers the sidebar's last lines.
- The folded sidebar's last icon is no longer cut off in the smallest window.
- Igloo Hold'em: your speech bubble and the result no longer cover your cards, and the small table's words have room.
- Snow Run's Igloo board shows names in the smallest window.
- Igloo 21: tags, buddies and names at the friends' table no longer overlap in the smallest window.
- Igloo 21: **Next hand**, **See the board** and **Take a seat** are in the middle like the other buttons.
- Mr. Walrus's speech bubble in Igloo 21 points at Mr. Walrus again.
- A big buddy's aura no longer covers **Cut a brick** or gets cut off when trying something on.
- Mods: in the smallest window the buttons go under the words instead of over them.
- Buttons, links and sliders that stand side by side are level with each other.
- Downloads says **Choose folder** while there is no folder yet.
- The Mods page's list of games lines up with its title.
- Numbers have a comma for thousands everywhere, and huge ones are written right.
- Home counts only the friends who are here.
- Banada Admin: in a small window the Server page's buttons go under its title, and the cards are evenly spaced.
- Banada Panel: in a small window the page is no longer cut off on the right.
- The dealer is called **Mr. Walrus** everywhere; some pages still said "the Old Walrus".
- Igloo 21 wrote "the walrus" in some places and "the Walrus" in others.
- Brick by Brick's "Early risers" memory now says five more snowmen each time it is picked, which is what it does.

### Behind the scenes
- **Banada Admin, "Only me":** a release reaches only the owner's PCs until he gives it to everyone, so he can try it first.
- **Banada Admin, closed for work:** one switch shuts Banada for everyone else with a message of his choosing, and keeps approvals, buddies, shells and saves.
- Banada counts how your games go (hands, rolls, wins), kept on this PC only and sent nowhere.
- **Banada Admin redone:** it looks like Banada, opens on Today (status, what needs you, release, the message),
  has a Setup page for set-once things, and Friends in tabs with filled boxes.
- Banada Admin can choose the Discord role that hatches the Out of the Ice buddies, and the buddy reset is now a big
  red button.
- A full release no longer runs the tests again when they have already passed on GitHub for the same commit.
- While Banada is in development, releases skip the tests and use faster build settings, so they take a fraction of the time. The download is a little bigger.
- A release says before it starts if the website's download can't be updated because GitHub is signed out.
- Banada Admin can draw stall pictures from your words, with your own OpenAI key.
- Banada Admin: pick how a stall thing moves and how fast, and see it move as your friends will.

## [0.32.0] - 2026-12-22

### Added
- **Igloo Hold'em:** real Texas Hold'em, dealt by the Old Walrus. Play solo against the buddies, each with a temper
  and a tell of its own, or sit down with up to five friends at the friends' table.
- **Chips games or shell games:** a chips game is free and the Walrus pays the winners. In a shell game everyone
  puts in 25, 50 or 100 shells and the winners take the pot.
- **The Lucky Tusk** goes to whoever won last, and Home shows who is at the Hold'em table. The friends' table needs
  the new site server.
- **Optional music for Polar Pulse:** the owner can share recorded tracks for the Nights with approved friends.
  Banada fetches them by itself; without them the Nights play as before.
- **Spotify Jam invites:** start a Jam in Spotify, copy its invite link and press **Share Jam** on the music
  player. Friends on Banada are asked if they want to join, with a **Join** button on Home.
- **Release Banada from Banada Admin:** the Health page shows what is new, asks once, and releases with a progress bar.
  Banada Admin can be closed meanwhile, and a step that fails after publishing can be tried again by itself.
- **Admin: Copy invite** (Health page) copies a ready-to-send message with the download link.
- **Admin: set a friend's Minecraft name** yourself, under Usage > People.
- **A Bot page in Banada Admin** (owner only): the music that's playing, where the bot posts, role menus and the
  bot's settings, without opening the web panel. The Discord bot card moved there from Health.
- **Movies & shows:** ask for something to watch from inside Banada, pick seasons, and see how far your requests
  are. Sign in with Plex (the account you watch with). The owner approves or declines on the same page.
- **Banada Panel can look after several servers:** they're listed down the side with what's running and on
  which port, and it warns you if two would use the same one. Removing one from the list leaves its files alone.
- **Update a server's Minecraft version safely** (Panel and Admin): see which mods are ready first; the world, mods
  and settings are saved, and **Undo update** puts them all back.
- **Make a new Minecraft server from Banada Panel or Admin:** pick Vanilla, Fabric, NeoForge or Paper and a
  version, or start from a Modrinth pack, and it is downloaded and set up in its own folder.
- **Banada Panel and Admin can back up your world by themselves:** every few hours while the server runs, keeping the
  latest ones and one a day for a week. Off until you turn it on, under Backups. Backups you make are never deleted.
- **A pop-up when a friend sits down at Igloo 21,** so you know when to pull up a chair. Switch it off in Settings,
  under General. Do Not Disturb stops it too.

### Changed
- **Your buddy and its games are on one screen:** one menu holds your buddy, Polar Pulse, Igloo 21, Snow Run and
  Brick by Brick, with the Pantry and the Snow Market as a pair on the right, and a click swaps what's under it.
  Each game has its own colour and your buddy's name is in its glow. The Games tab and its Play button are gone.
- **Igloo 21's buttons sit in the middle of the table:** Double, Hit, Stand, Split and Surrender, all one size,
  at your own table, the friends' table and the hands of the day.

### Fixed
- **The Old Walrus's tusks are in front of its bow tie,** not behind it.
- **The site server stays up when its update fails:** the one that was running is put back.
- A world restore that fails part way (a full disk, say) now leaves your world as it was.
- The Minecraft server's daily restart now happens while Banada Panel or Admin is minimized.
- The server can no longer be started while a backup is being restored, and closing the app waits for that work.
- **Banada stays in the tray when it starts with Windows.** Its window came up by itself anyway.
- **Packs show up right after you sign in**, or once you're let in. Before, they could stay missing for a long time.
- **Request help copes with slow internet:** the download carries on where it got to instead of starting again, gives
  up with a clear message if nothing arrives, and its bar no longer fills long before it's done. If it doesn't get
  through, the person who runs Banada is told (needs the new site server and Banada Admin).

## [0.31.0] - 2026-12-22

### Changed
- **WinUtil's app list is much shorter:** the apps sit side by side in columns. Hold the mouse over one to read what
  it is, and press its arrow for the website.
- **Settings is in tabs** (General, Buddy, Friends, Updates and Help) with much less text, so there's far less
  scrolling. The longer explanations show when you hold the mouse over a line.
- A Minecraft pack with an update now just says which version you have and how big the download is. Hold the mouse
  over it for the rest.
- **Banada Wrapped** is put away for now. Your year is still being counted.
- **The games are easier to reach.** Your buddy's page has a new Games tab: pick Polar Pulse, Igloo 21, Snow Run or
  Brick by Brick and press Play. The Pantry and the Snow Market sit at the top right of that page, and the game pages
  use the same switch to hop between games.
- Your buddy no longer gets a box around it when you point at it in the folded sidebar.

### Added
- **Banada sends its own activity log** to the person who runs it: what it did, what was slow and what broke, so
  problems can be found without you reporting them. No paths, file names you send, messages or passwords. The
  usage switch in Settings stops it. Needs the new site server.
- **Zoom with the mouse wheel:** hold Ctrl and scroll to make everything bigger or smaller. The page stays where it
  is while you do.
- **The friends' table** in Igloo 21: pull up a chair with your friends, five seats against the Old Walrus, everyone
  picking at the same time. Bet your own shells, or play for fun when the purse is empty. When the whole table beats
  the Walrus, everyone gets 5 shells more. Your shells never go to anyone else, and if the server goes off, your bet
  comes back. Friends at the table say so under their buddy on Home. Needs the new site server.
- **Your buddy on your desktop.** A new switch in Settings (off until you turn it on) lets it stroll along the bottom
  of your main screen while Banada is open or in the tray. It leaves for games, anything fullscreen, Do Not Disturb
  and battery, and never takes your keyboard. Right-click sends it home.
- **Hands of the day** in Igloo 21: the same ten hands for every friend, once a day, with play chips. See who did
  best, what everyone did with each hand, and yesterday's board. Finishing is worth 15 shells, and the best of a day
  wears a crown until the next one is handed out. Needs Discord sign-in and the new site server.
- **Show friends your song:** switch it on and friends see what you're listening to under your buddy, such as
  "Sam is listening to Drake - One Dance" on their card. Off until you turn it on, under Settings, "What friends can see".
- **Play in voice:** join a Discord voice channel and press it on the music player. Banada Bot plays your song
  there, from where you were, and your own player pauses. Needs signing in.
- Six new achievements for looking after your PC: run Check my PC, sort out what it finds, and use Repair on a pack.
- **A Polar Pulse board:** under the Nights, see how far your friends got on the one you picked, who cleared it,
  their pearls and their Aurora clears.
- **Disk space**, a new page under Tools: how full your drives are, how big your games and folders are, and a
  few things that are safe to clear (graphics shader cache, temporary files older than a week, crash reports,
  the Recycle Bin). Nothing is ticked until you tick it, and each says what happens first. Check my PC's "See
  what takes up space" now opens it.
- Village things to buy with shells, in the Snow Market's new Village tab: a door flag, a stovepipe, a crescent moon, a boardwalk and more for the village under the bear on Home.
- Friends now see the things you set out at your spot in the village, and you see theirs.
- Fireworks, sky lanterns, sparklers and a round of cocoa in the Village tab: use one and your friends see it.
- Village projects everyone chips shells into: a gate, a great spruce, a bell, a bandstand, a Snow Walrus and a wishing hole. When a pot is full it is built in every friend's village, for good. You see who chipped in, never how much.
- Once the wishing hole is built, toss in 5 shells a day and get a wish back.
- The village bandstand lights up while you, or a friend who is showing their song, has music playing.

### Behind the scenes
- The Download button on thomasg.ca works again: each release is now put on GitHub Releases, and the button gets the installer from there.
- With the whitelist switch on in Banada Admin, the Minecraft server folder also gets a list of friends' buddies, ready
  for a mod to show them.

## [0.30.0] - 2026-12-21

<!-- release: big -->

### Added
- Three new themes in Banada and Banada Panel: Hearth, Aurora and the light Daylight. Your current theme stays.
- **Visits get an answer.** When your buddy has been to a friend's igloo, it comes home and tells you, and your friend
  can wave back with one click. While a friend's buddy is over, yours stays up for it.
- **Treats as gifts.** Send your buddy over with a sardine or a salmon for your friend, paid in shells, up to three a
  week. Shells themselves never move between friends.
- Both need the new site server and the new Banada on both ends.
- **A new buddy's things open as it grows.** It starts with Snow Run, the Pantry and Igloo 21. Polar Pulse and Brick
  by Brick thaw after a few days together, and the Snow Market once it has grown up a stage. The buddy tells you when
  something opens. Buddies that are already here keep everything.
- Playing a Steam or Epic game you installed mods for through Banada now helps your buddy grow, like a Minecraft pack.
- Your buddy now grows from playing with it: a few minutes in any of its games, or a visit sent or received.
- A new buddy starts with 100 shells, and Igloo 21 says what the game is before your first hand.
- **Zoom:** Ctrl and + or - make everything bigger or smaller, as in Discord, and Ctrl and 0 puts it back. It is
  also under Settings, "Size", and is remembered. Banada Admin has the same keys. A window never zooms further
  than it has room for, and in a narrow one the sidebar folds down to its icons by itself. Banada Panel gets the
  keys with its next release.
- The music player has a volume knob: drag it, scroll over it or use the arrow keys. It turns the player's volume
  in Windows' volume mixer.
- Banada Admin marks friends who have the same name as another friend.
- **More lights for your igloo** in the Snow Market: paper lanterns, aurora lights and icicle lights for the dome
  (one set out at a time, String lights included), and path lamps by the door, which go with any of them. With more
  on the stall, how many things rest each Monday now varies.
- **Your buddy picks things up as it grows.** Between its stages come four little moments: a new habit, a few new things to
  say, a keepsake on its page and a mark on its growing-up line.
- **A new Snow Market thing every month.** From December: a paper star for the top of the igloo, a little ice rink, a snow
  mailbox, a kite, snowdrops and a campfire. This month's has its own card at the top of the market. Three things fit on
  the ground by the igloo at once; setting out a fourth brings the oldest inside.

### Changed
- Refreshed Sleepy Bear and B logos and icons.
- Outlines and progress lines in the Igloo and Dark themes are brighter, so they are easier to see.
- The buddy's page has three tabs: Today, Collection and About.
- The "Mini-games" entry in the sidebar is now your buddy's name. It opens the buddy's page, with the games, the
  Pantry and the Snow Market from there.
- Home: your friends now stand right under the bear, as its village, before the Wrapped parcel and the greeting. In a
  low window the bear and the village are drawn smaller, and the parcel and greeting take one row each, so Play (or the
  cards) is in sight without scrolling.
- Asking for help and sending files no longer add growth points. They still count for the "three tools" achievement.
- The Old Walrus now tops an empty purse up to 50 shells instead of handing over 100.
- Brick by Brick's rounds are now called Winters, and Lantern row is now Lantern path.
- "Let buddies visit" moved to What friends can see in Settings.
- Clearer words on Snow Run's page, under Request help, at the hatch and before the first question.
- WinUtil now uses a version that has been checked for Banada. Newer versions arrive with a Banada update.
- Banada keeps to the newest pack list it has seen.
- **Your buddy is awake when everything is up to date.** It potters about by the igloo (looks around, pokes the snow, hops,
  wanders off and back, looks up), and sleeps only late at night or when you have been away from the window a while. With a friend's buddy visiting it stays up and keeps to its own spot.

### Fixed
- Home with a friend around: a friend who just came in stands beside your buddy instead of behind it, the speech tag
  points at your buddy's head, and the friends' row is centred, with each buddy beside its little igloo and its name
  under it. The count over the row leaves you out.
- The music player's buttons and progress line sit in the middle of the bar.

## [0.23.0] - 2026-12-21

### Added
- Four new buddies: reindeer, lynx, sea otter and snow crab. Buddies you already have stay as they are.
- Banada Admin's Buddies page can start everyone's buddy over, with or without what is in their igloo.
- **Music player:** while Spotify or another player is playing or paused on your PC, a small player at the bottom of
  Banada shows the cover, title and artist, how far the song is, and buttons for shuffle, previous, play/pause, next
  and repeat. Click the progress line to jump in the song. No sign-in, and what you listen to never leaves your PC.
  Buttons your player doesn't support are greyed out. Turn it off in Settings.

### Changed
- **Signing in with Discord now protects your PC's code.** Settings shows a short code for your PC, the one to send
  Thomas if he asks. Once you have signed in on a PC, your friends list, help requests and sent files there need you
  to stay signed in. Packs and updates work as before. Needs the new site server.
- One Discord account at a time on a PC: sign out before somebody else signs in there.
- **Being in the Discord server no longer lets you in by itself.** People with the role Thomas chose there get in
  without asking, for as long as they have it; everyone else waits until Thomas approves them. Whoever was already
  let in as a server member stays in until a role is chosen. Needs the new site server and an updated Banada Bot.
- Banada Admin: pick that role on the Health page. **People** says how each person is approved, with "Keep approved"
  for those you didn't approve yourself.
- The site copes better with slow or dropped connections.
- Banada Admin: "Remove approval" for a person, approving a PC by its short code, and the Discord name of whoever
  is asking for help.

## [0.22.0] - 2026-12-21

### Fixed
- Updating a Minecraft pack keeps the memory you gave it in Prism. If you had not set any, a PC
  with enough memory now gets a fitting amount.

### Added
- **Friends get onto your Minecraft server by themselves.** Turn it on in Banada Admin (Usage, People). A friend
  with your chosen Discord role, or whom you approve, types their Minecraft name in Settings and is whitelisted.
  Removing their approval or blocking them takes them off again; names you added by hand are never removed.
  Needs the new site server, Banada Admin, Banada and Banada Panel.
- **Banada Wrapped, "The First Winter":** until January 31 a wrapped parcel waits on Home. Up to four cards told
  by your buddy, then a postcard to copy or save as a picture. You choose what goes on it (friends' names are off
  unless you turn them on), and nothing leaves your PC.
- A "Founding friend, winter 2026" stamp for everyone who was here before 2027, and a Keepsakes shelf on your
  buddy's page where the postcard can be opened again.
- **You choose what friends see.** Banada asks once which extra things you want to share, with nothing ticked:
  your PC card, what you install and update, and the game you're playing on Discord. Change them any time in
  Settings, "What friends can see". It only asks again when there is something new to choose.
- **Your game on Discord** (off unless you turn it on): your Discord profile can say "Playing" and the name of the
  Steam or Epic game running on your PC, also while Banada waits in the tray. The name is never sent to Banada's
  site.
- **Help history.** The Activity page lists the times you asked for help ("Help from Thomas"): when, who helped,
  how long it took and any note about it. You only ever see your own, and no password is kept. Banada Admin's
  Inbox has "Past help" with everyone's, where you can write a note on each. Needs the new site server.
- **Show friends your PC** (off until you switch it on). Friends can see your processor, graphics card, memory and
  whether Windows is on an SSD, with a score out of 1000: a stronger PC scores higher. Nothing else about your PC is
  shared.
- **Show friends what you play with** (off until you switch it on). A line under your buddy says which pack you just
  installed or updated ("Updated Banada SMP to 2.0.3"), for a week.
- Click a buddy on Home to see their card. Click your own to see exactly what friends see.
- Banada Admin's Buddies page shows the PC and score of friends who share it. Needs the new site server.
- **Buddy visits.** Click a friend's buddy in the lineup on Home and send yours over from their card, and now and then a buddy
  wanders over by itself. A visitor stands beside your buddy for about an hour of Banada being open and leaves a
  small surprise: a few shells, a sardine or just footprints. The buddy page has a guestbook, and having 5
  different friends over, or visiting 5, earns a new hat (the Wardrobe achievement now counts four hats). Your own
  buddy never leaves home; "Let buddies visit" in Settings turns visits off. Needs the new site server.

### Changed
- **The igloo on Home is a Sleepy Bear now**, with its door in the middle. It sleeps while nobody else is on; when a
  friend is here it wakes, the aurora comes out, and their buddy in the lineup gets a little igloo of its own.
- Settings has one place for everything about sharing, "What friends can see": Appear Offline and the Discord
  switches moved there. Do Not Disturb has its own box.
- Banada, Banada Admin and Banada Panel: screen readers can now read the buttons, links and other controls.

### Fixed
- **Banada Panel:** the Players tab follows who is online again on Minecraft 26.4, which words its messages differently.
- Banada Admin: in a low window, the version at the bottom of the side bar no longer sits on top of "Health".
- Banada Admin: in a small window, the Mods page fits: its buttons and links no longer run off the right edge or
  over each other.
- Banada: in a small window, a pack's name on Mods no longer runs into its Install button, and on Minecraft the
  Prism Launcher buttons go under the words instead of squeezing them into a thin column.
- Banada: a big buddy's aura is no longer cut off at the top in Brick by Brick.
- Banada Admin: the status bar says "1 request", and the glow of the "ON AIR" sign on Health is no longer cut off.
- Banada: in your buddy's menu on Home, how to earn a hat is no longer cut off, and in a small window the menu
  scrolls instead of running off the bottom.
- Banada: the cards on Home show their second line instead of cutting it off ("Send files").
- Banada: WinUtil has its own icon, so it no longer looks like Settings in the folded sidebar, and a sleeping
  buddy's "Z Z Z" is no longer cut off there.

## [0.21.0] - 2026-12-21

### Added
- One reroll per person, ever: on their buddy's page a player can see one other free animal
  and keep either one. The other is free for somebody else again.
- Banada Admin, Buddies: "Edit buddy", a testing tool that changes anything about a friend's
  buddy (animal, colours, temper, aura, stage, name, hats, igloo contents). It reaches apps
  from this version on; needs the site server updated too.
- Releases are announced in Discord by Banada Bot: the release script posts the new version and its notes
  once the download is checked.
- Banada now keeps count of your year, for a look back later (nothing shows yet): days opened, time in packs,
  installs, games and the like, one file per year in the data folder. It stays on this PC; nothing of it is sent.
  The numbers of 2026 are kept too.
- **Brick by Brick,** a new game among the mini-games. Your buddy cuts snow bricks, a little crew keeps cutting
  while you are away (up to 8 hours), and the bricks build a village with an igloo for every friend. Friends who
  are in visit theirs and speed the crew up, and you can wave at one once a day. It pays a few shells a day and
  once for each landmark; bricks can't be bought with shells. When the Aurora tower stands you may let the village
  melt (the Thaw) for frost stars, a memory and a snow globe.

### Changed
- **New logos:** a sleeping bear is Banada's icon and its installer; a neon B marks the tray, the title bar,
  Banada Admin and Banada Panel.
- **A shorter sidebar:** Mods, Minecraft and Mini-games are under Play, Downloads and Send files under Files,
  WinUtil and Check my PC under Tools. Sections open and close with a click and stay the way you left them.
  The folded sidebar still shows every icon.
- **Auras have a new "Power-up" look:** a sunrise flare, an afternoon shockwave, sunset bolts or a night
  blizzard, with more energy in how they move. Everybody keeps their own aura, colours and all. Hearts are
  gone: they are embers now, and stars are called sparks.

## [0.20.3] - 2026-12-21

### Added
- One animal per person. When a friend signed in with Discord hatches, the site records that animal as theirs
  (`claimed` in `buddies.json`; older buddies keep theirs) and tells every Banada which are taken (`taken` in the
  `/buddies` answer). Later hatches roll, still tilted by the questions, only among the free animals, also for
  "Skip, surprise me". Once all are taken a new buddy is a repeat, and Banada Admin's Buddies page says so.
- **Banada listens instead of checking.** Gifts from Banada Admin, new pack versions, a new Banada and your message
  to friends now arrive within a second or two, while Banada is open and while it waits in the tray (a gift or a
  new Banada then shows a Windows pop-up). If Banada was closed, it all arrives the next time it opens. The site
  only says *that* something changed; Banada then fetches it the usual, signed way. Needs the new site server.

## [0.20.2] - 2026-12-21

### Fixed
- Snow Run keeps the row of games at the top, like the other games, so you can switch from there. The Pantry
  and the Snow Market stand apart from the games, as boxes on the right.

## [0.20.1] - 2026-12-21

### Added
- **Friends see what your PC is busy with:** a small line under a friend's buddy on Home says "Installing a pack",
  "Updating the pack", "Playing Minecraft" or "Getting help". Only what Banada itself knows.
- **Appear Offline** (Settings, "You and your friends"): your buddy stays in your friends' lineup, but never as
  online, and without that line.
- **Do Not Disturb** (same place): no Windows pop-ups from Banada, no chatter from your buddy, and no waving when a
  friend comes in.
- **Insurance, even money and surrender in Igloo 21.** When the walrus shows an ace you can insure half your bet,
  which pays 2 to 1 if it has a blackjack, or take even money for your own blackjack. Surrender instead of your
  first move gives half your bet back. For shells, not for treats.

### Changed
- **Igloo 21 plays like an online casino's table:** eight decks, any two cards of the same value split (a king and
  a ten again), up to four hands, and split hands can be doubled. The rules are printed on the table.
- Friends now see you as online while Banada runs in the tray too, not only while its window is open.

## [0.20.0] - 2026-12-21

### Added
- **Buddies page in Banada Admin:** every friend's buddy with what is in their igloo (shells, treats, treat jar,
  Snow Market things). "Give or take" sends shells, sardines, salmon, aurora jellies and Snow Market things, or
  takes them away; it arrives the next time their Banada is open, counts once, and never goes below nothing.
  Friends get a note for a gift ("A gift from Thomas"); taking away is quiet. A gift that hasn't arrived yet can
  be taken back. Banada now tells the site what is in its igloo, for the owner only (never other friends).
- **Your buddy is a little unhinged.** Once in a while, out of nowhere, it says something rude, crude or way out of
  line instead of its usual small talk (at most twice a day). Don't like it? Settings has a switch.

### Fixed
- When the Minecraft server is off, your buddy no longer stands there repeating it. It says so once, keeps its
  lantern, and goes on dancing, talking and doing its tricks.

## [0.19.1] - 2026-12-21

### Added
- **Your buddy dances to your music.** When a song or a video plays on your PC, your buddy bobs along on Home and
  on its own page, each temper in its own way, with a few notes in its glow around it. Now and then it says
  something about the song. What you listen to never leaves your PC, and Settings has a switch for it.

### Changed
- **Igloo 21 says clearly when a round is over.** A banner in the middle of the table shows who won, what you
  gained or lost and both totals, and stays until the next deal. The walrus turns its hidden card over and
  draws slowly enough to follow, your purse shows the change, and "Deal again" is one click with the same bet.
- Only two cards of the same rank can be split in Igloo 21 (two kings, not a king and a ten).

### Removed
- The jagged bit of ice around a young buddy. It looked like a crown.

## [0.19.0] - 2026-12-21

### Added
- **Four questions before your buddy hatches:** a tug of war, a banana to judge, the hour you like best and
  what you'd save from an ice floe. Your answers tip the scales for who comes out, and "How we met" in its
  menu remembers them. "Skip, surprise me" works too. The answers never leave your PC.
- **Every buddy has an aura.** A halo, rings, ribbons or a night curtain, in its own colours, with its own
  little charms and its own way of moving. It comes from your answers and no two are the same, so friends'
  buddies have their own too. An elder's burns brighter.
- **A buddy you already have** keeps everything, and will tell you it is missing something. The same four
  questions, once, find its aura.
- Banada Admin: a hand-picked buddy can have a hand-picked aura.
- **Polar Pulse.** Ride a glowing ice floe through six Nights, each to its own music, with one key: hop on
  the ice, swim under it, glide off cliffs. Every obstacle stands on a beat. Three pearls hide in each Night, practice
  lets you drop lanterns to start from, and hitting every beat is an Aurora clear.
- **Igloo 21.** Blackjack against the Old Walrus, for shells or your buddy's treats. Leaving in the
  middle of a hand keeps it on the table.
- **Shells**, play money you find by opening Banada, playing and growing your buddy up. They can't be bought
  with real money, cashed in or given away.
- **The Pantry.** Feed your buddy treats: it has a favourite to find out, learns three tricks as its treat jar
  fills, and five treats in one week make it a day older. It is never hungry, and nothing is lost by not feeding it.
- **The Snow Market.** Scarf, earmuffs, shades and a bow tie to try on, things to set out around the igloo on
  Home, and extras for the games. Three things change every Monday, and nothing is gone for good.
- Fish from Snow Run turn into sardines for the Pantry, up to three a day.
- **Buddies talk a lot more, and about you.** Almost 700 lines instead of 62. Your buddy says hello when you
  open Banada and has something to say every few minutes while you're on Home: about the time of day, the
  season, your favourite pack, friends who are here, your slides and fish, its hat, or nothing at all.
  - It remembers: a first pack, a record slide or the day it grew up may come up again weeks later.
  - It has running jokes that go on for weeks. Each kind of temper has one of its own.
  - It cheers (or complains) after a slide in Snow Run.
  - Pet it from its menu. It likes that.
  - It pauses for longer when you're busy, says nothing while you play, and "Shh" in its menu keeps it
    quiet. What it remembers stays on your PC.
- **Sign in with Discord.** Your buddy, your friends' buddies, Request help and Send files go with your
  Discord account now, so your buddy is the same on every PC. The button is in Settings, on Home, and
  at the door the first time Banada opens. Discord tells Banada only your name and picture. Packs
  and updates work without signing in, exactly as before. All of this appears by itself once the owner has
  set up signing in; until then Banada shows nothing of it, and buddies work as they did.
- Everyone in the owner's Discord server is let in by itself; the owner approves anyone else.
- Banada Admin: **People** on the Usage page shows who signed in, whether they are in your Discord server and
  their PCs, with Approve, Block (all their PCs at once), Sign out and which PC's buddy they have, plus
  who hasn't signed in yet. The Health page has the Discord client secret, which turns signing in on, and "Friends have to sign in".

### Changed
- **Every animal has its own words for its age.** A bear starts as a cub, an owl as an owlet, a hare as a leveret,
  a fox as a kit, a seal as a pup, a narwhal as a calf, a penguin as a chick and a puffin as a puffling.
- On your buddy's page only its next stage can be seen. The ones after it are sealed in frosted ice with
  a glitching signal inside. The ice cracks when you point at it, and breaks when your buddy grows up.

### Removed
- The rare aurora that 1 in 20 buddies had, and its louder post on Discord. Nobody's buddy is rarer than
  anybody else's.

### Fixed
- The buddy is back in the sidebar at Banada's normal window size. The WinUtil entry had pushed it out.

## [0.18.0] - 2026-12-21

### Added
- **WinUtil.** Chris Titus Tech's Windows Utility has its own page in Banada: install, update or uninstall
  240 apps, apply and undo tweaks, change Windows preferences and DNS, add Windows features, run fixes,
  remove built-in apps and choose how Windows Update behaves. Banada gets the newest release and its lists
  straight from Chris's GitHub, checks the file, and lets WinUtil's own code do the work.
  Nothing runs before you have seen the whole list and pressed the button. Changes to Windows make a
  restore point first unless you untick it, and risky tweaks and ones that can't be undone are marked.

## [0.17.0] - 2026-12-21

The dark theme is also in Banada Panel 0.3.0.

### Added
- **The sidebar folds** down to its icons, for more room: the button beside the logo, or Ctrl+B. Point at
  an icon for its name. Banada remembers it.
- **A name wheel for buddies.** A buddy's name is now picked from a wheel of 196 names instead of typed:
  scroll it, drag it, use the arrow keys, type a letter, or press "Surprise me". A buddy that already has
  a name keeps it, and that name is on its wheel too.
- **A dark theme** for Banada and Banada Panel: violet on black, like Banada Admin. Turn it on under
  Theme in Banada's Settings, or with "Theme" in Banada Panel's title bar. It changes at once, and
  the look you know stays the default.

## [0.16.0] - 2026-12-21

### Added
- **Your buddy's own page.** Click your buddy in the sidebar: how it feels now, its traits, name and hats,
  what you did together (days, packs, hours played, slides, fish), how far it is from growing up with a
  sneak peek of what it becomes, and its six moods.
- **Buddies grow faster when you do things.** Bringing in an update or a pack, using a tool (Check my PC,
  Repair, Request help, Send files), playing a pack and sliding in Snow Run give growth points on top of the
  day's. Each counts once a day, up to twice as fast as before, and the page shows what still counts today.
- **Twelve achievements**, from a first pack to 100 days. Four of them come with the hats.
- Banada Bot also tells the updates channel when a buddy grows up or earns an achievement (needs the
  newest bot and Banada Admin; the switch for new buddies covers it).

### Changed
- The buddy in the sidebar shows its mood too: asleep, with a parcel, a lantern, a friend or a worried "!".
- The site checks how far a friend's buddy can really be, so nobody's can be made to look older.

## [0.15.0] - 2026-12-21

### Added
- **Discord profile:** while Discord is open, a player's profile shows that they're in Banada, or which
  Minecraft pack they're playing and for how long, with their buddy in the corner. Settings has a switch to turn it off.
- **Send files.** A new page to send files to the owner: drop them in or choose them, add a note if you
  like, and send. Up to 2 GB a file. A sending that was cut off goes on where it stopped. Only approved
  PCs can send.
- Banada Admin: friends' files are in the **Inbox**, with who sent them, their note and the size, and
  Open folder, Save to and Delete. The Discord bot tells you too, if it's linked. Files wait in
  `uploads` in your workspace (you can choose another folder) until you delete them, and nothing is
  opened by itself. A friend can have 5 GB waiting and everyone together 20 GB, and nothing more is
  taken while that drive has under 20 GB free.

## [0.14.0] - 2026-12-21

### Added
- **Check my PC** is a real health check: waiting Windows updates and restarts, blue screens, sudden
  shutdowns and graphics driver crashes in the last 30 days, hardware errors, drives that are failing
  or logging errors, graphics card and drive temperatures, antivirus, memory in use, days since the
  last restart, a laptop on its battery, and a screen running below its refresh rate. What needs
  attention comes first, and the owner sees the same in Banada Admin's Inbox.
- **Buddies.** The first time Banada opens, a block of ice waits at the door. Three taps, and your buddy
  steps out: one of eight animals with its own two colours and temper, and about one in twenty with an
  aurora. Which one you get follows from your PC's Banada ID; there are no swaps. You name it.
  - It lives beside the igloo on Home and in the sidebar, and shows how things are: asleep when all is up to
    date, a parcel when updates wait (say yes and it brings them in), pacing while something installs, a
    lantern when the server is off, worried when something broke.
  - It grows up with the days you open Banada: Hatchling, Fledgling (20 days), Grown (90), Elder (250).
    It never goes backwards, and there is nothing to feed.
  - Click it to rename it, wear the hats it earned (a toque, a scarf, goggles, a lantern) or play.
  - **Snow Run**, a small game: hop the ice spikes, slide under the icicles, catch the fish.
  - Banada's icon by the clock is your buddy's head, with an amber dot when it has a parcel.
  - Nothing moves if Windows' "Animation effects" are off.
- **Friends' buddies.** Everyone's buddy lines up on Home, lit up while its owner has Banada open; point at
  one to see how far along it is. When a friend comes in, your buddy waves. Snow Run has a shared Igloo
  board. Friends see your buddy, its score, your first name and whether Banada is open; turn off the usage
  switch in Settings to stay out of it.
- Banada Bot welcomes each new buddy in the Discord updates channel (needs the newest bot; there is a switch
  for it in Banada Admin, Health, Discord).
- Banada Admin: **Pick a buddy** on a friend's card in Usage gives them another one.
- Banada Admin: **Block** on the Usage page, for a PC or an internet address you don't recognise.
  The site refuses it everything from its next request, even with access control off. Nothing is
  blocked automatically; the page lists who is blocked, with Unblock.

### Changed
- Home's smallest window is a little taller (660), so the sidebar's entries and buttons never overlap.
- **Banada Admin is black with violet lines** instead of navy with cyan ones, so its window can't be
  mistaken for Banada's. Banada and Banada Panel look the same as before.

### Fixed
- **Check my PC** lists every drive built into the PC, not only the ones Banada and Prism use.

## [0.13.0] - 2026-12-21

Released together with Banada Panel 0.2.1, which has the same console change.

### Added
- **Repair** for installed packs, on the Minecraft page and beside Uninstall on Mods: Banada checks
  every file and puts back the missing and damaged ones. Worlds, screenshots and settings stay;
  "Repair and reset settings" also puts the pack's settings back. It names mods that aren't from the pack.
- **Check my PC**: disk space, graphics driver, memory, Windows and Java, with what to do about each.
- The Minecraft server's status ("Online, 3 playing") on Home and on its pack.
- Banada Admin: an **Inbox** with friends asking for help, their reports and failed installs, each
  with what their PC looks like (Windows, memory, graphics card and driver age, free space, Java).
  A failure leaves the list by itself once it works.
- GitHub builds the Windows app, its installer and the portable zip from the public source on every
  push (`.github/workflows/build.yml`), ready for free code signing once SignPath accepts the project.
- **Banada stays in the tray** when its window is closed (Settings can turn that off), still
  checking for new pack versions and showing a Windows pop-up for each; clicking it opens Banada.
  The tray menu has Open, Check for new versions and Quit. Settings can also start Banada in the tray
  when you sign in to Windows. Only one Banada runs: starting it again shows the open one.
- **Discord**, through the owner's Banada Bot: Banada Admin posts each published pack update (with
  its "what's new" note) in the bot's updates channel, tells the bot how the Minecraft server is
  doing for its `/server` command, and the site server has the bot DM the owner when a friend asks
  for help, sends a report or an install fails. Set it up on Health → Discord.

### Changed
- A failed install, a report and Request help also send what Check my PC finds.
- Banada Admin: reports moved from Usage to the Inbox, and friends' addresses are folded away on Usage
  and gone from Health (still logged).
- Banada Admin and Banada Panel: the server console leaves out Minecraft 26.4's harmless "Player ...
  standing on air - force-sending blocks below", which came up at every jump. `logs/latest.log` still has it.

### Fixed
- Banada Admin: Inbox, Usage and Health each keep their own scroll position, and Usage has no empty gap.
- Banada Admin: helping a friend uses your RustDesk login. RustDesk's free public servers now only let
  you connect while you are logged in (RustDesk, Settings, Account); your friends don't need to be.
- `install-server.ps1` no longer says the server didn't start when access control is on.

## [0.12.1] - 2026-12-20

### Fixed
- **Request help** checks that a request can get through, and that the PC is approved, before it
  downloads or starts anything. It tries again after a network hiccup, and says what is wrong instead
  of always "the server may be off". The error log now has the cause of a failed connection.

## [0.12.0] - 2026-12-20

### Added
- **Request help** in Banada's sidebar: one click, and the owner can see and control the friend's PC,
  with nothing to install, set up or accept. A bar says who is connected, on top of every window,
  with Stop always there. It uses RustDesk (downloaded the first time, about 25 MB, and checked), with
  a new password for each session that stops working when the session ends.
- Banada Admin: a "wants help" bar with **Connect**, which opens RustDesk on the friend's PC with the
  password filled in. Only approved PCs can ask, and a request disappears when it ends or the
  friend's Banada closes.

## [0.11.0] - 2026-12-20

### Added
- Banada Admin: a Minecraft pack has a **version** and **author** you can set, and a linked pack
  keeps them the same as Prism's (the version and author fields of Prism's Modrinth and CurseForge
  export windows). Set them in Prism and the next sync sends them to friends; set them in **Review
  and sync** or **Edit details** and Prism gets them once it's closed. Later updates count up from
  there by themselves (2.0.0, 2.0.1) and Prism follows. If both changed, Banada asks which to use.
  A version can only go up.
- Banada shows who made a Minecraft pack.

## [0.10.0] - 2026-12-20

### Added
- Banada Admin: **Sync from Prism** on the Minecraft page. Link a pack to your Prism instance once
  (or make a new pack from one), and Banada shows how far Prism is ahead of your friends and your
  server. **Review and sync** lists every changed mod and file, lets you choose where each mod goes
  (friends, server, both, leave alone; it's remembered), then does it all in one go: the server
  stops, gets its new mods and starts, and friends get the update once it runs. If the server won't
  start, its old mods go back and friends get nothing. No more exporting a zip, though importing one
  still works. Files unticked in Prism's export list (`.packignore`), worlds, logs and caches never
  ship, and mods that are only on the server stay as they are.

### Changed
- **Push to client pack** also updates a linked pack's Prism instance, so the next sync doesn't undo
  it. It refuses while Minecraft is open or when the file also changed in Prism, and keeps a copy of
  the file it replaces.
- **Pack sync** notices a mod that was built again without a new version number.

## [0.9.0] - 2026-12-20

Released together with Banada Panel 0.2.0, which has the same Mod settings tab.

### Added
- **Mod settings** tab on the Server page and in Banada Panel: every mod's config files, matched to
  their mods, as forms (switches, dropdowns, numbers, text, lists) with the file's comments as help.
  TOML, JSON (and JSON5), `.properties` and YAML; other text files, and anything a form can't show,
  as text. Saving changes only the value itself, so comments and layout stay. Shows what differs
  from the defaults with Reset, searches all mods' settings, keeps the newest 20 copies of each file
  (`banada-config-backups\`) with Restore, warns while the server runs and shows "Restart needed".
- Banada Admin only: **Push to client pack** there copies a config into the pack chosen on Pack sync
  (it asks before replacing a different file, or when a setting looks like a password).

## [0.8.4] - 2026-12-20

### Added
- **Banada Admin installer** (owner only, never published): `release.ps1` now also builds
  `target\admin-gui\<version>\banada-admin-<version>-setup.exe` (`installer/banada-admin.iss`, per
  user, Start menu and desktop shortcut, `%LOCALAPPDATA%\Programs\Banada Admin`) and runs it
  silently when Banada Admin isn't open. When it is open, its "Restart to update" runs that
  installer and starts the new version. The installed copy finds the repository through
  `repo.txt` beside its exe, for updates and the Release button.
- The admin's Usage page has **Clear log** (it asks first): the usage log starts again, and a copy
  of the old one is kept in `usage\cleared-<date>-<time>\`. Friends' names, approved PCs and reports stay.

## [0.8.3] - 2026-12-20

### Added
- **Access control**: the admin's Usage page can turn on "approved PCs only". Then the site hands
  the pack list, manifests and pack files only to apps whose install id the owner approved (each
  friend's card has Approve), and refuses everyone else with a plain "this PC isn't approved" in the
  app. Installing and updating Banada stays open. Off until turned on (`usage\approved.json`).
- Settings shows "This PC's code" (the install id) with a Copy button, to send to the owner.
- **Banada Panel** (`banada-panel`), the Server page as a standalone Windows app anyone can download
  to run their own Minecraft server: its own name, icon, settings, log, installer
  (`installer/banada-panel.iss`), signed update feed and version (0.1.0). It has nothing of Banada's site,
  keys, accounts or packs. Release it with `scripts/release-panel.ps1`.
- The code is MIT-licensed (`LICENSE`). `SECURITY.md` says how to report a problem, and the README
  says what the apps send and to whom.
- The installers give Windows' installed-apps list a publisher link, a support link (issues) and
  an updates link.

### Changed
- **New names and icons.** The apps call themselves "Banada" and "Banada Admin" (window title,
  taskbar and the exe's details in Task Manager and Properties), like "Banada Panel". Each has a
  line-art neon icon in the Line Igloo look: an igloo with a coral door for Banada, the same with
  an amber key for Banada Admin. `scripts/icons.py` draws them.
- The app always sends its install id to Banada's own site, since it is what lets the PC in. The
  Settings switch now only asks the site not to log what you fetch (`X-Banada-No-Usage`).
- `POST /report` needs an install id, and the site takes at most 20 posts an hour from one address.
- The usage log stops growing at 50 MB a month, so a stranger can't fill the disk.
- The admin's tunnel light and "already serving" check treat a 403 as "up".
- The Server page's code moved into shared crates, `mccp-core` (the server folder and process,
  mods, Modrinth, backups, players, stats) and `mccp-panel` (the page), so a fix lands in both the
  admin tool and Banada Panel. The admin keeps its settings (same `mc_*` keys) and its own
  Pack sync tab.
- `banada-admin release` takes `--app` (default `banada`) to publish another app's feed.

## [0.8.2] - 2026-12-20

### Fixed
- The admin's update check gives an admin build 5 s to answer `--version`, then stops it (builds
  before 0.8.1 open a window instead of answering).
- `install-server.ps1` starts the server again, up to 5 times, if it doesn't answer after the swap.

## [0.8.1] - 2026-12-20

### Added
- **Admin update notice.** After a release, the admin tool sees the site's new version (what
  the background server serves) and, when the matching admin build is on this PC
  (`target\release`, or `target\admin-gui\<version>\`), shows "Banada admin X is ready" with
  "Restart to update". It waits while the Minecraft server runs inside the tool or a job is busy.
  `banada-admin-gui.exe --version` prints the build's version.

### Changed
- The admin tool has the app's frameless window: its own title bar with minimize, maximize and
  close, resizable from the edges.

### Fixed
- `install-server.ps1` puts the new server in as a fresh file, stops any old server holding the
  port, and only reports success when the server's log shows the new version starting.

## [0.8.0] - 2026-12-20

### Added
- **Server name maker.** The admin Server page's Settings tab builds the server-list message
  from pieces, each with one of Minecraft's 16 colours and bold, italic, underline,
  strikethrough or scrambled, with a preview like the game's server list and the raw `§` code.
  (A colour code turns the formats before it off, as in the game.) Overview shows the preview.
- **Friend profiles.** The site server now logs where each request came from (Cloudflare's
  `CF-Connecting-IP` and `CF-IPCountry`). Each install on the Usage page is a profile: its full
  ID (with Copy), every address it used, what it did, and its visits (runs of requests with what
  happened in each). A name on Health opens that profile. Settings tells friends the site notes
  the address, like any website.

### Changed
- **No Publish page.** Changes go out where they are made: Minecraft's import is "Import and
  publish" (with a what's-new note), saving a Minecraft pack's details or a game's name
  publishes too, and the message to friends is "Save and send". Anything still waiting (a
  publish that failed, a hand edit) shows on Health with "Publish all changes", and Health's
  nav dot lights up. Health also holds the ON AIR sign and this PC's server.
- Players tab: the operator, whitelist and ban lists follow the server's files by themselves
  (every 2 s, and quickly just after a command), so a deop shows without leaving the tab.
- Client: cards have more space between lines; Minecraft's Prism card goes away once Prism is
  found (a small line at the bottom still offers "Use another copy"); Downloads' "Save to" is
  one quiet line instead of a card; Settings uses the Line Igloo switch instead of radio buttons.

## [0.7.0] - 2026-12-20

### Added
- **Admin Health page.** One page for what can really hurt: both signing keys present and the
  ones built into Banada, when they were last backed up ("I backed them up today", asks again
  after 90 days; the nav shows a dot until then), the background server's version against the
  admin tool's, the tunnel, a full site check on request, each friend's app version (behind
  ones in amber), and a Release button that runs `scripts\release.ps1` in its own window with
  the notes typed there.
- **"Send to Thomas".** Settings has a "Something wrong?" card: the friend types what happened
  and presses "Send to <owner>"; Banada posts its diagnostics (already redacted) and the note to
  the owner's site. Reports show on the admin Usage page, newest first, with a Copy button.
- **Install outcomes.** After each install, update, removal or download the app posts one line
  saying which pack and version, and whether it worked (with the plain-English reason if not),
  only while "Send my ID" is on. The admin Usage page lists them per friend in green or red.
- The site server takes exactly two small `POST`s for this, `/event` (2 KB) and `/report`
  (32 KB), only with an inbox folder (`ServerOptions::with_inbox`: the usage folder, never
  served), at most 300 an hour in all, with every field checked; monthly files stop at 10 MB.
- **Home is a Play screen.** Each installed Minecraft pack gets a row with a Play button
  (coral for the first one) that starts Prism on it, or "Update and play", which updates the
  pack and starts the game once the update is in. Steam games with an installed mod pack get
  a Play row too (Steam starts the game). The igloo shrinks when there is something to play.
- **A first-run guide on Home**, while nothing is installed yet: get Prism Launcher, install a
  pack, then sign in and play, with a plain note that Prism asks for the Microsoft account the
  first time. Steps already done are marked.
- **Admin: a Server page for the Minecraft server friends join.** Pick the server's folder
  (remembered) and it shows which server runs there (Fabric, Forge, NeoForge, Paper or vanilla,
  with the loader and Minecraft versions), how it starts, whether the EULA was accepted and the
  main `server.properties` settings. It lists the mods in `mods/` by their real names and
  versions, flags mods made for another loader, and turns mods off and on (`.jar.disabled`;
  nothing is deleted).
- **Admin Server page runs the server.** Start, Stop (the server's own `stop`, so the world is
  saved), Restart and Kill (after a warning), a status tag and uptime, the live console with a
  filter, a command box with Up/Down history, the Java to use (found on this PC, or picked) with a
  warning when it's too old for the Minecraft version, memory settings, and accepting the EULA.
  Forge and NeoForge start from their args files, so the memory settings apply. Closing the admin
  tool stops the server properly.
- **Server settings.** A Settings tab edits `server.properties` as a form (message, players, game
  mode, difficulty, world, whitelist, port, view distance and more), with every other key under
  "Other settings". Saving changes only the lines that changed and keeps the old file beside it.
- **Mods from Modrinth.** Check for updates finds newer versions of the server's mods for its
  loader and Minecraft version; Update (or Update all) swaps them in, keeping the old jars in
  `mods\.removed\<time>`. A search adds new server-side mods and names what else they need.
  Downloads come only from Modrinth's CDN and are checked against its SHA-512.
- **World backups and crashes.** A Backups tab zips the world (also while the server runs: it
  pauses saving and flushes first) into `banada-backups`, lists the backups and restores one,
  moving the current world aside rather than deleting it. When the server crashes, Overview shows
  the crash report's cause with a link to the file, and it can start the server again by itself
  (at most 3 times in 10 minutes).
- **Pack sync.** The Server page compares the server's mods with a Minecraft pack from the
  workspace: missing on the server, turned off there, different versions, only on the server,
  and a different Minecraft or loader version. Buttons copy the pack's jars in, use the pack's
  version, or turn mods on or off. Mods only for players' games (Fabric `environment: client`)
  are left off the server. The pack itself is only read.
- **Players, performance and a daily restart.** A Players tab shows who is online (followed
  from the console) with Kick and Make operator, adds people to the whitelist, operators or bans
  by name, and lists the whitelist, operators and bans with a remove button for each. Overview
  shows the server's CPU and memory over the last few minutes and checks TPS. The server can
  restart itself every day at a set time, warning players 5 and 1 minutes before and optionally
  backing up the world first.

### Changed
- The Mods card on Home no longer has its own "Check for updates" button; Home's "Check now"
  covers it.
- **What's new notes and a message from the owner.** The admin Publish page has a "What's
  new" box: the note goes into the signed pack list with every pack that gets a new version in
  that publish (packs that don't change keep theirs). Friends see it on Home's update row and
  on the Minecraft page. A "Message to friends" card (saved in `mock/site.json`, sent with the
  next publish) puts a message on everyone's Home, with the owner's first name ("A message
  from Thomas"). Both are optional catalog fields (`notes`, `message`, `owner`), so older apps
  ignore them.
- **Works while the server is off.** Banada saves every verified pack list and file list (with
  its signature) in the data folder (`saved\`). When the site can't be reached, the Mods,
  Minecraft and Downloads lists show the saved copies, checked against the content key again,
  so installed packs can still be launched and removed. Installs and updates always use the
  live site. The status line says "Server offline · … Installed packs still work.", and the
  sidebar says "Up to date" instead of "Signed by server".

### Fixed
- Minecraft packs no longer ship the owner's memory setting (`MaxMemAlloc`, `MinMemAlloc`,
  `OverrideMemory`, `PermGen` in `instance.cfg`), so a friend's Prism uses its own. A pack
  imported earlier gets a warning on the Publish page until its export is imported again.
- Error messages say "Banada" instead of "the installer" and "the mod server", and no longer
  advise running anything as administrator.
- The install page shows the pack's and game's names instead of their ids.
- The Usage page no longer shows a "fetched N times" count per pack (it counted app opens,
  not installs); it shows when the pack was last looked at. Times read "3 h ago" instead of UTC.

## [0.6.0] - 2026-12-20

### Changed
- **New look: "Line Igloo".** Banada and the admin tool now look like an igloo lit by neon on
  an arctic night: thin glowing outlines on a dark navy ground, page titles in a neon script
  (Yellowtail), labels and buttons in DM Mono capitals, body text in DM Sans. Home shows a neon
  igloo drawing over the greeting. The sidebar is numbered and shows whether the pack list was
  signed and when it was last checked. Only the one main action of a screen is coral.
- The Minecraft "settings you changed" step has a KEEP MINE / REPLACE switch per file and
  a reminder that worlds, maps and backups are never touched.
- The admin tool's Publish page shows an ON AIR sign while the site is being served.
- Inter and JetBrains Mono are no longer bundled.

## [0.5.0] - 2026-12-20

### Added
- **An app icon.** Banada and the admin tool have their own icon in the taskbar, Start menu
  and installer.
- **Standalone server.** `banada-server.exe` serves the site on its own, with no window and
  without the admin GUI open. `scripts\install-server.ps1` sets it up as a per-user scheduled
  task that starts at log-on and restarts itself; `scripts\release.ps1` swaps in the new exe
  after a release. It logs to `%LOCALAPPDATA%\BanadaServer\server.log` and keeps the usage log.
- The admin GUI notices when the background server already uses its port and says so, instead
  of showing a red "port in use" error.
- **Usage log.** The app sends a random ID and its version to Banada's own site (never to GitHub),
  and the site server writes a private log of who fetched what. The admin tool has a Usage page
  where you name each ID, and `banada-admin usage --site <site>` prints the same summary.
  Settings has a "Send my ID" switch for friends who would rather not.

### Changed
- **Prism closes for you.** If Prism Launcher is open when you install, update or remove a
  Minecraft pack, Banada asks first, then closes Prism itself (a normal close, never forced) and
  carries on. If Prism doesn't close, nothing is changed and you're told why.

## [0.4.1] - 2026-12-19

### Changed
- **Faster installs.** Mod packs and Minecraft packs download up to six files at a time instead
  of one after another, so packs made of many small files no longer wait on each request in
  turn. Every file is still checked against the signed pack list before anything is installed.

## [0.4.0] - 2026-12-19

### Changed
- **A livelier look.** Banada draws its own title bar (the Windows frame is gone): the logo, and
  minimize, maximize and close buttons; drag it to move the window, double-click it to maximize,
  and resize from any edge. Closing still waits for running work, as before.
- Buttons, progress bars, the logo and the selected page use a violet-to-pink gradient; cards
  have soft shadows and lift on hover; the navigation has icons; Home opens with a greeting and
  shows each feature with its icon; hover and selection fade in.
- Long names and descriptions wrap beside their buttons instead of running under them, and the
  Mods table cuts long names with "…" and drops its Version, Size and Files columns when the
  window is narrow. The Mods table and pack panel show pack names instead of their ids.
- Scroll bars sit at the window's right edge and no longer cover the text.

## [0.3.0] - 2026-12-18

### Added
- **Signed pack lists.** The admin tool signs `catalog.json` and every manifest with the owner's
  content key; the app checks the signature before using them and refuses anything unsigned or
  changed, with a plain message. Apps up to 0.2.0 ignore the signatures.
- **Copy diagnostics** in Settings: version, Windows version, how Banada is installed, its
  folders, the last server checks and recent errors, without paths to your own files.
- The admin tool keeps a log (`%APPDATA%\banada-admin\logs\admin.log`); Publish opens its folder.
- **Close anyway** when closing during a task: tasks stop where it's safe, then Banada closes.
- **Minecraft packs through Prism Launcher.** A Minecraft page lists the owner's modpacks. Banada
  finds Prism Launcher (or you point it at your copy, or it downloads and runs Prism's official
  installer, checked against the release's SHA-256), installs each pack as its own Prism instance
  `Banada-<pack>`, and Launch opens it in Prism, joining the pack's server if it has one. Updates
  show on Home like mod packs. Your other Prism instances and Prism's settings are never touched;
  worlds and their backups, screenshots, logs, Distant Horizons data, map and waypoint data
  (JourneyMap, Xaero) and seen player names are never part of a pack, so updates and
  removal leave them alone. When an update would replace settings you changed (keybinds and video
  in `options.txt`, mod configs, the server list), you choose file by file which to keep; mods and
  everything else always update. A replaced setting is backed up and put back if you remove the
  pack. Installing and removing wait until Prism is closed.
- Admin: **Import Prism export** (GUI Minecraft page and `banada-admin import-prism`): shows what
  will ship and what never does, drops this PC's Java and play-time settings from `instance.cfg`,
  and stores the pack in `mock/minecraft/<id>/`. Importing a newer export publishes a new
  version. Name, description and server address are editable.

### Changed
- Uninstalling removes only the folders the install created (once empty); a folder you already
  had stays, even if empty. An update that drops files removes the folders it made for them.
- An update that reuses files says "Checking existing files" instead of "Downloading pack".
- Admin: "Publish all" leaves out packs with no files (listed as a warning); the public address
  light turns green right after publishing; the install-place settings have plain labels.
- **The admin tool looks like the app.** A left side bar leads to Mods, Downloads and Publish.
  Downloads is a simple list: name it, drop files in, publish. No games or install settings.
  Mod packs keep their game; where files install is under "Advanced options". Plain words
  throughout (no "slug", "resolver" or "kind").
- **One Publish button** shows what will change (new and updated packs, versions, size) and
  publishes everything at once, with progress.
- The public address light now tells "nothing published yet" from "can't be reached".
- Download packs move into their own folder (`mock/downloads/`) the first time the new admin
  tool opens a workspace. Their ids and published versions stay the same, so friends see no
  update.

## [0.2.0] - 2026-12-18

### Added
- **The app is now a hub.** A side bar leads to Home, Mods, Activity and Settings. Home greets
  you, shows a card per feature (Mods says how many packs are installed and offers "Check for
  updates") and the latest activity.
- **Activity page:** work in progress with a progress bar and Cancel, and a list of what
  finished, failed or was cancelled. A dot on Activity in the side bar means something new.
- **Settings page:** choose whether the app opens on Home or where you left off; shows the
  version and the data folder. Settings are kept in `settings.json` next to the install
  records; a damaged settings file is set aside and the defaults are used.
- Closing the window while something is installing is refused with a short explanation.
- The app now ships its own UI font (Inter), so text looks the same on every PC.
- The program is now `banada.exe`. A **portable copy** keeps its data in a `data` folder next
  to the exe when a `portable.txt` file sits beside it; otherwise data stays in
  `%LOCALAPPDATA%\BanadaMods` as before.
- A log file (`logs\banada.log` in the data folder, at most about 2 MB) records startup, tasks
  and errors. Settings has an "Open log folder" button and says whether the copy is installed
  or portable.
- **Banada updates itself.** It looks for a new version shortly after it opens and every 6 hours
  (this can be turned off in Settings, which also has "Check now"). A new version shows a bar at
  the top, a dot on Settings and the release notes. "Update" downloads the installer, checks it,
  and restarts Banada on the new version; a portable copy instead saves the new zip to Downloads.
  Updates must be signed with the owner's key, and every download is checked before it is used;
  if anything goes wrong nothing changes and a plain message says what happened (also on the
  next start, if an update didn't finish). Test versions are never offered to normal copies.
- A **Windows installer** (per user, no administrator rights): Start menu shortcut, optional
  desktop shortcut, and an entry in Windows' installed apps. Uninstalling keeps your mod
  records, so mods installed by Banada can still be removed later.
- **Downloads page:** packs of plain files (wallpapers, tools, documents) are saved straight to
  a folder, nothing installed. Download a whole pack or tick single files and folders; save to
  Downloads or a folder you choose (remembered). Nothing is ever overwritten: a second copy is
  saved as "Name (1)". Each download shows progress and has Cancel (which leaves nothing
  behind); several can run at once, also while mods install. A history lists the last 50 with
  "Show in folder". Home shows how many packs there are to download.
- Downloads that break off (network drop, closing the app mid-file) continue where they
  stopped next time instead of starting over; every file is still checked in full.
- Admin: each pack has a kind, `mods` (installed into a game) or `files` (plain downloads),
  set in `pack.json` (`experience`) or the builder's kind dropdown.
- **Banada notices new content.** Shortly after it opens, every 15 minutes (can be turned off
  in Settings) and on "Check now", it looks for new versions of packs. Home gets an
  "Updates" section with a button per pack and badges on the Mods and Downloads cards, and
  each new version is announced once. Nothing is updated until you press the button. If the
  server can't be reached, only the status line says so ("Server offline · last checked").
- Mods updates say what changes (files added, changed, removed) and how much there is to
  download, and only download what actually changed: unchanged files are reused from the game
  folder after being checked.
- Downloads says when a pack you downloaded has a new version; "Download new version" saves
  it as a new copy next to the old one.

### Changed
- A mod pack only shows "Update" when the server has a *newer* version; if the server goes
  back to an older one, nothing is offered.
- **Breaking (server format):** the pack list is now `catalog.json`, one entry per pack with
  its kind. Publishing writes it and leaves a `games.json` that tells older copies to update.
- The admin GUI now has the same look as the app (shared colours, Inter, the app's buttons).
- New look: dark, rounded cards, one accent colour, Segoe UI for text and JetBrains Mono for
  paths and versions (spec in `reference/DESIGN.md`, shared code in the new `banada-ui`
  crate). The Mods screens work exactly as before, in the new style.

### Fixed
- Uninstalling now also removes the folders it left empty (never the game or Documents folder
  itself, and never a folder that still holds anything else).
- The game folder line no longer says "Not found" right after installing another pack for the
  same game.
- Choosing "Keep it" when asked to uninstall no longer hides the installed-version line.

### Changed (breaking: manifests are now schema 3)
- **Free install locations replace fixed roots and install targets.** Every top-level folder
  of a pack is a *location* with any name. pack.json `locations` gives each one a kind:
  `game`, `steam_workshop`, `ask` (the player picks the folder), `custom` (`C:/Games/Foo` or
  `%USERPROFILE%/Foo`), or a standard folder: `documents`, `downloads`, `desktop`, `pictures`,
  `music`, `videos`, `home`, `app_data`, `local_app_data`, `program_data`, `saved_games`
  (optional `folder` = subfolder). A folder without settings gets its kind from its name
  (`DOWNLOADS` -> downloads, `GAME` -> game, ...); any other name is `ask`. Several locations may
  share a kind.
- Verify files are optional everywhere. For `game`/`ask` they are a soft check: a picked folder
  without the file gets "that folder doesn't contain ..." with **use it anyway**. For other
  kinds a missing verify file still stops the install before anything is downloaded.
- A game location needs nothing: with no Steam app id or folder name the player just picks it.
- Admin: problems are now errors (block publishing) or warnings (shown only). Empty packs,
  games without `game.json` (named after their folder) and games without detection publish.
- Client: asks for each `game`/`ask` folder in turn and remembers them in the receipt.
- Formats: manifests use `locations` + per-file `location` (schema 3; older clients show
  "update the app"). Schema 1-2 manifests, old receipts (`root`, `game_path`, `targets`,
  `workshop_path`) and old pack.json `targets` are still read and converted. Receipts now store
  the folder each location used (`locations`), and uninstall works from those alone. The first
  publish after this change bumps every pack's patch version.

### Fixed (from a safety review of the change above)
- Two locations that are the same folder (or one inside the other) can no longer write one file
  twice: the install stops before downloading ("Two parts of this mod would be put in the same
  place...").
- Uninstall deletes only the backups it put back, never the whole backup folder, so an original
  kept for a file the player edited survives a later move or uninstall.
- A location whose folder is missing or unreachable (e.g. an unplugged drive) is skipped without
  freeing its originals; the client says how many files weren't touched.
- The link check only treats "not found" as missing; staging files (`.banada-part`) that are
  links are refused; folders are checked again right before each file is moved into place; an
  old receipt that can't be converted shows as a damaged record (with Repair).
- The public server address is now `https://banadaapp.thomasg.ca` (client default, admin tool and CLI;
  the admin tool updates old saved settings). `HOSTING.md` explains the tunnel, port 8787 and caching.

### Added
- Built-in web server for the site folder, so the admin tool itself is what the Cloudflare Tunnel
  points at (no Caddy/Python needed). Library: `banada_admin::server` (`start`, `ServerOptions`,
  `ServerHandle`, `RequestLog`), built on `tiny_http`. Serves only `GET`/`HEAD` of `/games.json`,
  `/manifests/<id>.json` and `/blobs/<xx>/<sha256>` (everything else 404, other methods 405),
  never follows links inside the site, streams files with `Content-Length`, supports a single
  `Range` (206/416), and sends `Cache-Control` itself (`no-cache` for JSON, `immutable` for blobs).
  - CLI: `banada-admin serve --site <dir> [--port 8787] [--bind 127.0.0.1]` prints one line per
    request until Ctrl+C.
  - Admin GUI: starts serving `<workspace>\site` on `127.0.0.1:<serve_port>` (default 8787) at
    launch when `auto_serve` is on (default); the status bar shows `serving :8787 [ stop ]`,
    `not serving [ start ]` or the reason it couldn't start (e.g. port in use) in red, plus a
    request count and the last request. `[ start ]`/`[ stop ]` are remembered. Closing the window
    stops serving. New config fields `serve_port` and `auto_serve` (old config files still load).
- Steam Workshop install target. A target `{ "resolver": "steam_workshop", "app_id": "<steam app
  id>", "folder": "<workshop item id>" }` (app id required and numeric; folder and verify file
  optional) sends files under the new root `STEAM_WORKSHOP` to
  `<steam library>\steamapps\workshop\content\<app id>\<folder>`, in the library that holds the
  game. Missing folders below `steamapps` are created; if the game isn't in a Steam library the
  install stops before downloading anything ("Couldn't find the Steam Workshop folder for this
  game. Is it installed through Steam?"). Workshop-only packs never ask for a game folder; a pack
  with game and workshop files finds each on its own. Receipts record the folder used
  (`workshop_path`, optional; old receipts still load) so uninstall works without Steam.
  Manifests stay schema 2.
- Client: the summary/path line names it, e.g. `steam workshop\480\2934567891`.
- Admin: a `STEAMWORKSHOP` folder in a pack (any case; `sources` keys `STEAMWORKSHOP/...`);
  `check_targets` requires a numeric app id and a workshop target for those files.
- Admin GUI: "steam workshop" in the target dropdown (after "epic install") with "steam app id"
  and "workshop item folder (optional)"; the tree shows `<steam workshop>`, files there extract to
  `<workshop>\...`.

### Changed
- Admin: install locations are set **per pack** instead of per game. `pack.json` gains `targets`
  (steam/gog/epic install with app id, install folder name and verify file; documents, appdata,
  local appdata with an optional subfolder; one per location). Published manifests are schema 2
  with `targets`; `games.json` stays schema 1. A pack without targets uses the game's old
  `game.json` detection settings, so existing workspaces keep working. Publishing/building refuses
  a pack whose targets a client couldn't use (files in GAME without a game install, missing verify
  file, two targets for one location, non-numeric Steam id) and names the pack; drafts that are
  only listed are never refused.
- Admin GUI: the main screen's game section is just display name and slug (older game.json
  settings are kept when saving). The builder has `[ install targets ]`, a window to edit the
  pack's targets with inline checks; the tree shows only locations that have a target or files.
  New packs start with a game-install target.

### Added
- Pack-level install targets (manifest `schema_version` 2; v1 manifests still work). A target
  says where one root goes: the game install (`steam`/`gog`/`epic`, found by detection) or
  Documents/AppData/LocalAppData plus an optional subfolder (`folder`) and an optional
  `verify_file` that must exist there (else: "Couldn't find ... on this PC, so nothing was
  changed", before anything is downloaded).
- Packs with no files in the game folder no longer look for or ask for the game. The library's
  path line then reads `installs to appdata\Foo (no game folder needed)`; it now follows the
  selected pack.
- Steam detection falls back to `steamapps\common\<folder>` in every library (accepted only if the
  verify file is there) when there's no app id or appmanifest. GOG/Epic detection is still not
  implemented (the player picks the folder).
- Receipts record the pack's targets (optional field, old receipts still load) so uninstall
  rebuilds the same folders offline. An empty `game_path` means "no game folder".

### Changed
- Upgrading a pack whose targets moved (or that dropped its game files) first undoes the old
  install in its old folders, instead of leaving those files untracked.
- Fixed stray spaces in the "damaged record was set aside" message.

### Added
- `admin-gui/` (`banada-admin-gui`): visual editor for the mod server, matching
  `reference/admintoolmain.png` and `reference/admintoolbuilder.png`. Main screen: games list
  (live/draft), game settings (store, app id, verify file, detect order) and a packs table.
  Builder: a folder tree that mirrors the game install, drop or add files (copied into the
  workspace), rename/delete folders, preview the manifest, "build only" (to `build/`, not live)
  and "build & upload" (publishes to `site/`). Header fields autosave. First run asks for a
  workspace folder (settings in `%APPDATA%\banada-admin\config.json`).
- Library: draft packs, per-pack publishing (`PublishOptions::only`), `plan` (live / modified /
  draft / unpublished), a hash cache, and workspace/folder editing with path validation.
- Manifests may carry `requires` (pack ids; shown by tools, not enforced by the client yet).

### Added
- `admin/` crate (`banada-admin`): command line that turns a mock directory into the static site.
  `publish` (hashes files, writes blobs/manifests/games.json, bumps versions automatically when a
  pack's files change), `check` (verifies a site as a client would), `prune` (lists/deletes unused
  blobs). The logic is a library so a future visual editor can reuse it.
- `example-mock/` is the source the example server is generated from.
- Admin library groundwork for a visual editor: `workspace` module (list/save/rename/delete games
  and packs; read a pack's file tree; add/rename/delete folders; copy dropped files and folders in,
  validated and link-free, recording where each came from in `pack.json` `sources`); `plan()`
  (Draft / Live / Modified / Unpublished per pack, writes nothing); `HashCache` to skip re-hashing
  unchanged files; `PublishOptions::only` to publish some packs and keep the rest as published.
  `pack.json` gains `draft` (never published; an empty pack is allowed only as a draft), `requires`
  and `sources`; `game.json` gains editor-only `store`, `install_folder` and `detect`.
- Manifests may list `requires` (ids of packs this one needs; display only). Optional and omitted
  when empty, so no schema bump.

### Added
- Install page (`reference/ui visual reference - installing page.png`): clicking install/update opens
  a full-window page with the five steps (download pack, verify files, extract files, copy into
  game folder, done), a 48-character purple progress bar with the current file, a timestamped
  log and `[ esc ] cancel`. Esc or Enter returns to the library when it finishes.
- Progress is now reported per phase with the file being worked on (`Progress` in core).
- New client look matching `reference/UI visual reference.png`: dark monospace theme (JetBrains Mono,
  SIL OFL, embedded in the exe), top bar, games sidebar with filter, tabs (all/installed/updates),
  pack table, "selected" panel, footer. Keyboard: Up/Down select, Enter installs, `/` filters.
- Several packs per game. `games.json` entries may have `game_id` and `game_name` (default to the
  pack's `id`/`name`); manifests may have `description`. Both optional, so no schema bump.
- The game folder is shown with how it was found ([auto], [saved], [manual]) and can be changed.
- Uninstall now asks "Remove this mod?" first (Yes, remove / Keep it).
- "Needs repair" status with a Repair button when the install record is damaged. Repair
  renames the bad record to `<id>.json.damaged` (never deletes it) so the mod can be reinstalled.
- Tests for the HTTP client (local test server) and for setting aside a damaged record.

### Changed
- Installing is now two passes: files are verified from disk, then prepared next to their
  destinations ("extract"; originals are backed up here), then moved into place ("copy").
  The game is untouched until the copy step, and cancelling works until then.
- Cancelling a download shows a neutral grey message instead of a red error.

## [0.1.0] - 2026-11-11

First milestone: a working client that installs and uninstalls mods from a static server.

### Added
- Cargo workspace with `core` (package `banada-core`) and `client` crates.
- Manifest format (`schema_version` 1): `games.json`, per-game manifests, content-addressed blobs.
  `Sha256` and `RelPath` are validated while parsing; unknown newer schema versions give an
  "update the app" error.
- Path safety: lexical rules plus rejection of symlinks/junctions along the real path.
- Steam detection (registry, `libraryfolders.vdf`, `appmanifest_<appid>.acf`) with a small VDF parser.
- Install: verified downloads into a temp folder, backups of overwritten files, atomic placement,
  crash-safe receipts, upgrades that keep original backups, rollback on failure.
- Uninstall: only touches files that still match what was installed; keeps originals when it
  leaves a changed file behind.
- eframe client: game list with status, install/update/uninstall, progress bar with cancel,
  folder picker with re-prompt, plain-English errors, worker thread with channels.
- Release profile tuned for a small portable exe (static CRT, LTO, `opt-level = "z"`).
- Example server content in `example-server/` for local testing.

[Unreleased]: https://example.invalid/compare/v0.2.0...HEAD
[0.2.0]: https://example.invalid/compare/v0.1.0...v0.2.0
[0.1.0]: https://example.invalid/releases/tag/v0.1.0
