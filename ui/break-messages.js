function cycleLine(arr, s){
  if (!arr || !arr.length) return ['',''];
  const d = s.day || {};
  const skipped = d.skipped || 0;
  const eligible = arr.filter(l => (l[2] || 0) <= skipped);
  const pool = eligible.length ? eligible : arr;
  const breaks = (d.taken || 0) + skipped;
  const hour = new Date().getHours();
  return pool[(breaks + hour) % pool.length];
}
const lines = {
  calm:{
    short:[
      ['Look up for a moment.','The distance is good for you.'],
      ['Rest your eyes.','Let the far wall do the work.'],
      ['Blink slowly.','Then find something farther away.'],
      ['Give your eyes','twenty quiet seconds.'],
      ['Stop reading the glow.','Read the room instead.'],
      ['Look beyond the screen.','Your focus will follow.'],
      ['Let your eyes travel.','They have been held close enough.'],
      ['Find the horizon,','even if it is only across the room.'],
      ['The screen will keep its place.','Your eyes need distance.'],
      ['Gaze off.','See how beautiful the sky is.'],
      ['Lift your gaze.','Let the world be larger than this window.'],
      ['Blink. Breathe.','Look farther.']
    ],
    long:[
      ['Leave the chair for a while.','Come back softer.'],
      ['Step away from the screen.','Your body needs the break too.'],
      ['Walk a little.','Let your eyes stop working so hard.'],
      ['Give your focus back to the room,','not the screen.'],
      ['Take a few quiet minutes','with no brightness in front of you.'],
      ['Move your shoulders.','Unclench your gaze.'],
      ['Stand up slowly.','Let the desk wait.'],
      ['Rest your eyes.','Change your distance, your posture, your pace.']
    ],
    due:[
      ['You have been close to the screen for long enough.','Look farther now.'],
      ['Your eyes have carried this session.','Give them a pause.'],
      ['This break matters.','Take it before the strain settles in.'],
      ['You stayed with the screen too long.','Step back for a moment.'],
      ['The work can hold.','Your eyes should not have to.'],
      ['Take this one seriously.','Your focus needs recovery.']
    ],
    ret:[
      ['Welcome back.','Start gently.'],
      ['Return slowly.','Let your eyes settle first.'],
      ['Begin again,','but with a softer focus.'],
      ['The screen is here.','You do not have to rush to meet it.'],
      ['Come back lightly.','Keep some distance in your eyes.'],
      ['Back to work.','Blink first.']
    ]
  },
  playful:{
    short:[
      ['Blink, twin.','The monitor is not your opp.'],
      ['Chat, we are staring','a little too hard.'],
      ['Look away real quick.','The pixels can wait.'],
      ['Your eyes are locked in.','Let them clock out for a sec.'],
      ['Morning check.','Blink before the day starts farming you.'],
      ['Midday screen stare is getting serious.','Look across the room.'],
      ['Night mode is not a personality.','Rest your eyes.'],
      ['Your blink rate','is fighting for its life.'],
      ['The screen won this round.','Blink and reset.'],
      ['Still staring?','Be so for real.'],
      ['The monitor is not going anywhere.','Look away.'],
      ['Look away','before your eyes start buffering.'],
      ['Touch distance.','Not grass, just distance.'],
      ['Blink like','you pay rent here.'],
      ['Go touch grass.','Indoor version counts.'],
      ['Caught staring in 4K.','Blink and look away.'],
      ['The screen is not him.','Give your eyes some distance.'],
      ['Log the eyeballs off','for twenty seconds.'],
      ['Your retinas are buffering.','Look at something far.'],
      ['Eye contact with the monitor is wild.','Look across the room.'],
      ['You skipped one. Fine.','But the eyes remember.', 1]
    ],
    long:[
      ['Stand up for a minute.','The desk does not own you.'],
      ['Stretch','before your posture becomes lore.']
    ],
    due:[
      ['We are not beating','the eye strain allegations.'],
      ['Your eyes are cooked,','respectfully.'],
      ['This is no longer focus.','This is pixel addiction.'],
      ['You stayed locked in too long.','Take this one.'],
      ['Twin, two skips is crazy.','Take this one.', 2],
      ['Third skip?','Beefing with basic self care now.', 3]
    ],
    ret:[
      ['Welcome back.','Tiny aura restored.'],
      ['Welcome back.','Soft focus, easy on the pixels.']
    ]
  }
};
