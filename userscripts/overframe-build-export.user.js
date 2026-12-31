// ==UserScript==
// @name         Overframe Build Export
// @namespace    https://github.com/dev-asya/Warframe-App
// @version      1.2.1
// @description  Adds an "Export build" button to Overframe build pages that copies the build's mods, arcanes, archon shards and Helminth ability.
// @match        https://overframe.gg/*
// @match        https://www.overframe.gg/*
// @grant        GM_setClipboard
// @run-at       document-idle
// @noframes
// ==/UserScript==

// Reads only the page that is open, and only when the button is pressed. It asks Overframe for
// nothing and sends nothing anywhere: the list goes to the clipboard, for the Builds page of
// Warframe Farming Tracker (or any text editor).

(function () {
  "use strict";

  const MODS = (
    "Abating Link|Abundant Mutation|Accelerated Blast|Accelerated Deflection|Accelerated Isotope|" +
    "Accumulating Whipclaw|Acid Shells|Acidic Spittle|Adaptation|Adept Surge|Adhesive Blast|Adrenaline Boost|" +
    "Aegis Gale|Aerial Ace|Aerial Bond|Aerial Prospectus|Aero Agility|Aero Periphery|Aero Vantage|Aerodynamic|" +
    "Afterburn|Afterburner|Agile Aim|Agility Drift|Air Martial|Air Recon|Air Thrusters|Air Time|Airburst Rounds|" +
    "Amalgam Argonak Metal Auger|Amalgam Barrel Diffusion|Amalgam Daikyu Target Acquired|Amalgam Furax Body Count|" +
    "Amalgam Javlok Magazine Warp|Amalgam Organ Shatter|Amalgam Ripkas True Steel|Amalgam Serration|" +
    "Amalgam Shotgun Barrage|Amanata Pressure|Amar's Anguish|Amar's Contempt|Amar's Hatred|Ambush|Ambush Optics|" +
    "Ammo Case|Ammo Chain|Ammo Drum|Ammo Stock|Anabolic Pollination|Anchored Glide|Anemic Agility|Animal Instinct|" +
    "Anti-Flak Plating|Anti-Grav Array|Anti-Grav Grenade|Anti-V|Anticipation|Antimatter Absorb|Antimatter Mine|" +
    "Antitoxin|Apex Predator|Arc Coil|Archgun Ace|Archgun Riven Mod|Archon Continuity|Archon Flow|Archon Intensify|" +
    "Archon Stretch|Archon Vitality|Argent Scourge|Argon Plating|Argon Scope|Armored Acrobatics|Armored Agility|" +
    "Armored Evade|Armored Recovery|Arrow Mutation|Assassin Posture|Assault Mode|Assimilate|Astral Autopsy|" +
    "Astral Bond|Astral Slash|Astral Twilight|Atlantis Vulcan|Atomic Fallout|Auger Strike|Augur Accord|" +
    "Augur Message|Augur Pact|Augur Reach|Augur Secrets|Augur Seeker|Auto Breach|Auto Omni|Automatic Trigger|" +
    "Auxiliary Power|Avenging Truth|Aviator|Axios Javelineers|Balanced Posture|Balefire Surge|Ballista Measure|" +
    "Ballistic Bullseye|Bane of Corpus|Bane of Grineer|Bane of Infested|Bane of Orokin|Bane of The Murmur|" +
    "Barrel Diffusion|Battering Maneuver|Beguiling Lantern|Bell Ringer|Berserker Fury|Bhisaj-Bal|Biotic Rounds|Bite|" +
    "Biting Frost|Biting Piranha|Blade of Truth|Bladed Rounds|Blast Shield|Blaze|Blazing Pillage|Blazing Steel|" +
    "Bleeding Edge|Bleeding Willow|Blending Talons|Blind Justice|Blind Rage|Blind Shot|Blinding Reave|" +
    "Blood For Ammo|Blood For Energy|Blood For Life|Blood Forge|Blood Rush|Bloodthirst|Blunderbuss|Body Count|" +
    "Bomb The Landin'|Bore|Boreal's Anguish|Boreal's Contempt|Boreal's Hatred|Botanist|Bounty Hunter|Brain Storm|" +
    "Breach Loader|Brief Respite|Bright Purity|Broad Eye|Brood's Oversurge|Brutal Tide|Brute Conditioning|" +
    "Bullet Dance|Burdened Magazine|Burning Claws|Burning Hate|Burning Wasp|Bursting Mass|Butcher's Revelry|" +
    "Buzz Kill|ByteRyte|Calculated Redirection|Calculated Shot|Calculated Spring|Calculated Victory|Calm & Frenzy|" +
    "Cannonade|Capacitance|Carnis Carapace|Carnis Mandible|Carnis Stinger|Carving Mantis|Cat's Eye|" +
    "Cataclysmic Continuum|Cataclysmic Gate|Catalyzer Link|Catalyzing Shields|Catapult|Cathode Current|" +
    "Cautious Shot|Celestial Nightfall|Celestial Stomp|Champion's Blessing|Chaos Sphere|Charged Bullets|" +
    "Charged Chamber|Charged Shell|Charm|Chilling Claws|Chilling Globe|Chilling Grasp|Chilling Reload|" +
    "Chromatic Blade|Clashing Forest|Cleanse Corpus|Cleanse Grineer|Cleanse Infested|Cleanse Orokin|" +
    "Cleanse The Murmur|Cleaving Whirlwind|Clip Delegation|Coaction Drift|Coil Recharge|Coiling Viper|Cold Arrival|" +
    "Cold Front|Cold Snap|Collision Force|Combat Discipline|Combat Reload|Combo Fury|Combo Killer|Combustion Beam|" +
    "Combustion Rounds|Comet Blast|Comet Rounds|Companion Weapon Riven Mod|Computer Cop|Concealed Explosives|" +
    "Concentrated Arrow|Concussion Rounds|Condition Overload|Condition's Perfection|Conductive Blade|" +
    "Conductive Sphere|Conductor|Constitution|Contagion Cloud|Contagious Bond|Contagious Spread|Containment Breach|" +
    "Contamination Casing|Continuity|Continuous Misery|Controlled Slide|Convulsion|Coolant Leak|Cordon|" +
    "Corrosive Projection|Corrupt Charge|Counter Pulse|Counterbalance|Counterweight|Covert Bond|Covert Lethality|" +
    "Crash Course|Crash Shot|Crashing Havoc|Crashing Timber|Creeping Bullseye|Creeping Terrify|Crescent Charge|" +
    "Crescent Devolution|Crimson Dervish|Critical Deceleration|Critical Delay|Critical Focus|Critical Meltdown|" +
    "Critical Mutation|Critical Precision|Critical Surge|Crossing Snakes|Crowd Dispersion|Crushing Ruin|" +
    "Cryo Coating|Cryo Rounds|Cull the Weak|Cunning Aspect|Cunning Drift|Cutting Edge|Cyclone Kraken|Da-Ren|" +
    "Damage Decoy|Damzav-Vati|Dark Propagation|Dead Eye|Deadly Efficiency|Deadly Maneuvers|Deadly Sequence|" +
    "Deceptive Bond|Decisive Judgement|Deep Freeze|Defiled Reckoning|Defiled Snapdragon|Deft Tempo|Depleted Reload|" +
    "Desiccation's Curse|Despoil|Detect Vulnerability|Diamond Skin|Dig|Directed Convergence|Disabling Conditioning|" +
    "Disarming Purity|Discharge Strike|Discipline's Merit|Dispatch Overdrive|Disruptor|Diversified Denial|" +
    "Dividing Blades|Divine Retribution|Dizzying Rounds|Double Tap|Double-Barrel Drift|Draining Bite|Draining Gloom|" +
    "Dread Ward|Dreadful Killshot|Dreamer's Bond|Dreamer's Wrath|Drifting Contact|Drive-Duster|Dual Rounds|Duality|" +
    "Duplex Bond|EMP Aura|Eagle Eye|Efficient Beams|Efficient Transferral|Eject Magazine|Electrified Barrel|" +
    "Electro Pulse|Electromagnetic Shielding|Elemental Sandstorm|Eleventh Storm|Elusive Posture|Elusive Retribution|" +
    "Embedded Catalyzer|Emergent Aftermath|Empazu-Shol|Empowered Blades|Empowered Quiver|Endless Lullaby|" +
    "Endoparasitic Vector|Endurance Drift|Enduring Affliction|Enduring Bastille|Enduring Strike|Enemy Radar|" +
    "Enemy Sense|Energizing Shot|Energy Amplifier|Energy Channel|Energy Conversion|Energy Field|Energy Generator|" +
    "Energy Inversion|Energy Nexus|Energy Siphon|Energy Transfer|Enhanced Durability|Enhanced Vitality|Enraged|" +
    "Entropy Burst|Entropy Detonation|Entropy Flight|Entropy Spike|Enveloping Cloud|Equilibrium|Equilibrium Audit|" +
    "Eroding Blight|Escape Velocity|Esti Vel-Ikha|Eternal War|Evasive Denial|Everlasting Ward|Evir-Ti|" +
    "Eximus Advantage|Exothermic|Expel Corpus|Expel Grineer|Expel Infested|Expel Orokin|Expel The Murmur|" +
    "Explosive Demise|Explosive Legerdemain|Exposing Harpoon|Extend|Extreme Velocity|Failsafe|Fanged Fusillade|Fass|" +
    "Fass Canticle|Fast Deflection|Fast Hands|Fatal Acceleration|Fatal Attraction|Fateful Truth|Fear Sense|" +
    "Feathered Arrows|Ferocity|Fetch|Fever Strike|Final Act|Final Harbinger|Final Tap|Finishing Touch|" +
    "Fireball Frenzy|Fired Up|Firestorm|Firewalker|Firewall|Fizzbang Flourish|Flailing Branch|Flak Shot|Flame Gland|" +
    "Flame Repellent|Flechette|Fleeting Expertise|Flow|Flux Overdrive|Focus Energy|Focus Radon|Focused Acceleration|" +
    "Focused Defense|Focused Prospectus|Follow Through|Fomorian Accelerant|Fortitude|Four Riders|Fracturing Crush|" +
    "Fracturing Wind|Frail Momentum|Freeze Force|Frenzied Posture|Frigid Blast|Frost Jaw|Frostbite|Full Capacity|" +
    "Full Contact|Fulmination|Funnel Clouds|Furious Javelin|Furor|Fury|Fused Crucible|Fused Reservoir|" +
    "Gaia's Tragedy|Gale Kick|Galeforce Dawn|Galvanized Acceleration|Galvanized Aptitude|Galvanized Chamber|" +
    "Galvanized Crosshairs|Galvanized Diffusion|Galvanized Elementalist|Galvanized Hell|Galvanized Reflex|" +
    "Galvanized Savvy|Galvanized Scope|Galvanized Shot|Galvanized Steel|Gaseous Quake|Gastro|Gastroparesis|" +
    "Gemini Cross|Ghost|Gilded Truth|Glacial Edge|Gladiator Aegis|Gladiator Finesse|Gladiator Might|" +
    "Gladiator Resolve|Gladiator Rush|Gladiator Vice|Gleaming Blight|Gleaming Talon|Gnashing Payara|Gorgon Frenzy|" +
    "Gourmand|Greedy Pull|Grim Fury|Grinloked|Growing Power|Guardian|Guardian Armor|Guardian Derision|Guided Effigy|" +
    "Guided Ordnance|Gun Glide|Gunslinger|Hall of Malevolence|Hallowed Eruption|Hallowed Reckoning|Hammer Shot|" +
    "Handspring|Hard Engage|Hard Reset|Harkonar Scope|Harrowed Hook|Harrowing Spire|Hastened Deflection|" +
    "Hastened Steps|Hata-Satya|Hawk Eye|Hayan-Dabor|Healing Flame|Healing Return|Health Conversion|Heartseeker|" +
    "Hearty Nourishment|Heated Charge|Heavy Caliber|Heavy Impact|Heavy Trauma|Heavy Warhead|Heightened Reflexes|" +
    "Hell's Chamber|Hellfire|Helminth Ferocity|Hemorrhage|Higasa Serration|High Noon|High Voltage|Hit And Run|" +
    "Hok-Kaal|Hollow Point|Hollowed Bullets|Holster Amp|Homing Fang|Hornet Strike|Howl|Hunt|Hunter Adrenaline|" +
    "Hunter Command|Hunter Munitions|Hunter Recovery|Hunter Synergy|Hunter Track|Hunter's Bonesaw|Hush|" +
    "Hushed Invisibility|Hydraulic Barrel|Hydraulic Chamber|Hydraulic Crosshairs|Hydraulic Gauge|Hyperion Thrusters|" +
    "Hypothermic Shell|Hysterical Assault|Hysterical Fixation|Iatric Mycelium|Ice Spring|Ice Storm|" +
    "Ice Wave Impedance|Icy Avalanche|Immolated Radiance|Immunity Resistance|Immuno Shield|Impaler Munitions|" +
    "Impenetrable Offense|Incendiary Coat|Inertia Dampeners|Infected Clip|Infectious Bite|Infectious Injection|" +
    "Infernum|Infested Impedance|Infiltrate|Insatiable|Instant Secure|Insulation|Intensify|Internal Bleeding|" +
    "Intrepid Stand|Intruder|Investigator|Ion Infusion|Iron Phoenix|Iron Shrapnel|Ironclad Charge|Ironclad Flight|" +
    "Irradiating Disarm|Jade's Judgment|Jagged Edge|Jahu|Jahu Canticle|Jet Stream|Jolt|Jugulus Barbs|" +
    "Jugulus Carapace|Jugulus Spines|Juice|Justice Blades|Kaal-zidi|Kavat's Grace|Keep-Clean|Khra|Khra Canticle|" +
    "Kill Switch|Killing Blow|Kinetic Collision|Kinetic Diversion|Kinetic Friction|Kinetic Ricochet|" +
    "Kitgun Riven Mod|Kumihimo Loading|Larva Burst|Laser Sight|Lashing Coil|Lashta-Vak|Last Herald|Lasting Covenant|" +
    "Lasting Purity|Lasting Sting|Leaded Gas|Lethal Momentum|Lethal Torrent|Lie In Wait|Life Strike|Lightning Dash|" +
    "Lightning Rod|Lingering Torment|Lingering Transmutation|Link Fiber|Link Redirection|Link Vitality|Live Wire|" +
    "Loaded Capacity|Lock and Load|Lohk|Lohk Canticle|Loose Chamber|Loose Hatch|Loose Magazine|Loot Detector|Looter|" +
    "Lorun-Tash|Loyal Companion|Loyal Merulina|Loyal Retriever|Lucky Shot|Mach Crash|Mad Stack|" +
    "Madurai Transmute Core|Mafic Rain|Mag Locks|Magazine Extension|Magazine Warp|Maglev|Magma Chamber|" +
    "Magnetic Capacity|Magnetic Claws|Magnetic Might|Magnetic Rush|Magnetic Strafe|Magnetic Strike|Magnetic Welt|" +
    "Magnetized Core|Magnetized Cycle|Magnetized Discharge|Magnum Force|Maim|Maiming Strike|Malicious Code|" +
    "Malicious Raptor|Malignant Force|Manifold Bond|Mark of the Beast|Marked Target|Martial Fury|Martyr Symbiosis|" +
    "Master Key|Master Thief|Master's Edge|Maul|Maximum Capacity|Measured Burst|Mecha Empowered|Mecha Overdrive|" +
    "Mecha Pulse|Mecha Recharge|Medi-Pet Kit|Medi-Ray|Melee Elementalist|Melee Guidance|Melee Prowess|" +
    "Melee Riven Mod|Mending Shot|Mending Splinters|Mentor's Legacy|Merciless Gunfight|Merulina Guardian|" +
    "Mesa's Waltz|Mesmer Shield|Metal Auger|Metal Fiber|Metamorphic Magazine|Metem-Erun|Metem-Hakh|Meteor Crash|" +
    "Meteor Munitions|Meticulous Aim|Mind Freak|Mischief|Mobilize|Modified Munitions|Molecular Conversion|" +
    "Molecular Fission|Molten Impact|Momentary Pause|Momentous Bond|Morphic Transformer|Mortal Conduct|Motus Impact|" +
    "Motus Setup|Motus Signal|Mountain's Edge|Muzzle Flash|Mystic Bond|Nano-Applicator|Napalm Grenades|" +
    "Naramon Transmute Core|Narrow Barrel|Narrow Minded|Natural Talent|Nebula Bore|Necramech Augur|" +
    "Necramech Aviator|Necramech Blitz|Necramech Continuity|Necramech Deflection|Necramech Drift|" +
    "Necramech Efficiency|Necramech Enemy Sense|Necramech Flow|Necramech Friction|Necramech Fury|" +
    "Necramech Hydraulics|Necramech Intensify|Necramech Pressure Point|Necramech Rage|Necramech Reach|" +
    "Necramech Rebuke|Necramech Redirection|Necramech Refuel|Necramech Repair|Necramech Seismic Wave|" +
    "Necramech Slipstream|Necramech Stamina|Necramech Steel Fiber|Necramech Streamline|Necramech Stretch|" +
    "Necramech Thrusters|Necramech Vitality|Necrophagic Vigor|Negate|Negation Armor|Netra|Netra Invocation|" +
    "Neutralize|Neutralizing Justice|Neutron Star|Night Stalker|Nightwatch Napalm|Nira's Anguish|Nira's Contempt|" +
    "Nira's Hatred|Nitro Boost|No Current Leap|No Return|Noble Cadence|Noctua Swarm|North Wind|Null Audit|Odomedic|" +
    "Omikuji's Fortune|Omn-Evi|Opportunity's Reach|Ore Gaze|Organ Shatter|Oull|Out of Sight|Overcharge Detectors|" +
    "Overcharged|Overextended|Overpressured Rounds|Overview|Pacifying Bolts|Pack Leader|Pain Points|Pain Threshold|" +
    "Panzer Devolution|Parallax Scope|Paralytic Spores|Parasitic Vitality|Parry|Partitioned Mallet|Patagium|" +
    "Path of Statues|Pathogen Rounds|Peaceful Provocation|Peculiar Audience|Peculiar Bloom|Peculiar End|" +
    "Peculiar Growth|Perfect Balance|Perpetual Agony|Persistent Posture|Phoenix Renewal|Photon Overcharge|" +
    "Photon Repeater|Physique|Piercing Caliber|Piercing Fury|Piercing Hit|Piercing Navigator|Piercing Roar|" +
    "Piercing Step|Pilfering Strangledome|Pilfering Swarm|Pistol Acuity|Pistol Ammo Mutation|Pistol Amp|" +
    "Pistol Elementalist|Pistol Gambit|Pistol Pestilence|Pistol Riven Mod|Pistol Scavenger|Plan B|Point Blank|" +
    "Point Strike|Pointed Wind|Poisonous Sting|Polar Magazine|Pool of Life|Pop Top|Poppin' Vert|Pounce|" +
    "Power Donation|Power Drain|Power Drift|Power Throw|Power of Three|Precision Conditioning|Precision Intensify|" +
    "Precision Munition|Precision Strike|Preparation|Pressure Point|Pressurized Magazine|Prey of Dynar|Primal Rage|" +
    "Primary Acuity|Primed Ammo Chain|Primed Ammo Stock|Primed Animal Instinct|Primed Bane of Corpus|" +
    "Primed Bane of Grineer|Primed Bane of Infested|Primed Bane of Orokin|Primed Bane of The Murmur|" +
    "Primed Blunderbuss|Primed Chamber|Primed Charged Chamber|Primed Charged Shell|Primed Chilling Grasp|" +
    "Primed Cleanse Corpus|Primed Cleanse Grineer|Primed Cleanse Infested|Primed Cleanse Orokin|" +
    "Primed Cleanse The Murmur|Primed Combustion Rounds|Primed Continuity|Primed Convulsion|Primed Counterbalance|" +
    "Primed Cryo Rounds|Primed Deadly Efficiency|Primed Dual Rounds|Primed Electrified Barrel|Primed Expel Corpus|" +
    "Primed Expel Grineer|Primed Expel Infested|Primed Expel Orokin|Primed Expel The Murmur|Primed Fast Deflection|" +
    "Primed Fast Hands|Primed Fever Strike|Primed Firestorm|Primed Flow|Primed Fulmination|Primed Fury|" +
    "Primed Heated Charge|Primed Heavy Trauma|Primed Magazine Warp|Primed Morphic Transformer|Primed Pack Leader|" +
    "Primed Pistol Ammo Mutation|Primed Pistol Gambit|Primed Point Blank|Primed Polar Magazine|" +
    "Primed Pressure Point|Primed Quickdraw|Primed Ravage|Primed Reach|Primed Redirection|Primed Regen|" +
    "Primed Rifle Ammo Mutation|Primed Rubedo-Lined Barrel|Primed Shotgun Ammo Mutation|Primed Shred|" +
    "Primed Slip Magazine|Primed Smite Corpus|Primed Smite Grineer|Primed Smite Infested|Primed Smite Orokin|" +
    "Primed Smite The Murmur|Primed Sniper Ammo Mutation|Primed Stabilizer|Primed Steady Hands|Primed Streamline|" +
    "Primed Sure Footed|Primed Tactical Pump|Primed Target Cracker|Primed Venomous Clip|Primed Vigor|Primo Flair|" +
    "Prism Guard|Prismatic Companion|Prize Kill|Proboscis|Prolonged Paralysis|Prosperous Retriever|Protect|" +
    "Protector Posture|Proton Jet|Proton Pulse|Proton Snap|Prototype Shock Coils|Provoked|Pummel|Purging Slash|" +
    "Purifying Flames|Push & Pull|Pyroclastic Flow|Quaking Hand|Quasar Drill|Quick Charge|Quick Correct|" +
    "Quick Escape|Quick Reload|Quick Return|Quick Thinking|Quickdraw|Quickening|Radiant Finish|Radiated Reload|" +
    "Radon Claws|Rage|Rail Guards|Range Advantage|Rapid Resilience|Ravage|Razor Mortar|Razor Munitions|Razor Shot|" +
    "Razorwing Blitz|Reach|Reactive Storm|Ready Steel|Reaping Chakram|Reaping Spiral|Reawaken|Rebound|" +
    "Recharge Barrier|Recover|Recrystalize|Recuperate|Redirection|Reflect|Reflection|Reflex Coil|Reflex Denial|" +
    "Reflex Draw|Reflex Guard|Regen|Regenerative Molt|Reinforced Bond|Reinforcing Stomp|Rejuvenation|" +
    "Relentless Assault|Relentless Combination|Rending Crane|Rending Strike|Rending Turn|Rending Wind|" +
    "Repair Dispensary|Repair Kit|Repeater Clip|Repo Audit|Reroot Rampage|Resilient Focus|Resolute Focus|Resonance|" +
    "Resourceful Retriever|Restorative Bond|Retribution|Retrieve|Revealing Spores|Revenge|Reverse Rotorswell|" +
    "Rhythm Guard|Rifle Ammo Mutation|Rifle Amp|Rifle Aptitude|Rifle Elementalist|Rifle Riven Mod|Rifle Scavenger|" +
    "Rift Haven|Rift Strike|Rift Torrent|Rime Rounds|Rime Vault|Ripper Rounds|Ris|Ris Invocation|Rising Skill|" +
    "Rising Steel|Rising Storm|Rolling Guard|Rousing Plunder|Rubble Heap|Rubedo-Lined Barrel|Ruinous Extension|" +
    "Rumbled|Runtime|Rupture|Rush|Sabot Rounds|Sacrifice|Sacrificial Pressure|Sacrificial Steel|Safeguard|" +
    "Safeguard Switch|Sanctuary|Sapping Reach|Savage Silence|Savagery|Savior Decoy|Sawtooth Clip|Saxum Carapace|" +
    "Saxum Spittle|Saxum Thorax|Scan Aquatic Lifeforms|Scan Matter|Scarlet Hurricane|Scattered Justice|" +
    "Scattering Inferno|Scavenge|Scorch|Searing Leap|Searing Steel|Secondary Wind|Security Override|Seeker|" +
    "Seeking Force|Seeking Fury|Seeking Shuriken|Seismic Bond|Seismic Palm|Seismic Wave|Self Destruct|" +
    "Semi-Pistol Cannonade|Semi-Rifle Cannonade|Semi-Shotgun Cannonade|Sentient Barrage|Sentient Incision|" +
    "Sentient Surge|Sepsis Claws|Sequence Burn|Serrated Edges|Serrated Rounds|Serration|Sey-Taph|Shadow Harvest|" +
    "Shadow Haze|Sharpened Blade|Sharpened Bullets|Sharpened Claws|Sharpshooter|Shattered Storm|Shattering Impact|" +
    "Shattering Justice|Shattering Storm|Shell Compression|Shell Rush|Shell Shock|Shelter|Shepherd|Shield Charger|" +
    "Shield Disruption|Shield Overload|Shield of Shadows|Shimmering Blight|Shivering Contagion|Shock Absorbers|" +
    "Shock Collar|Shock Trooper|Shocking Claws|Shocking Speed|Shocking Touch|Shockwave Actuators|" +
    "Shotgun Ammo Mutation|Shotgun Amp|Shotgun Barrage|Shotgun Elementalist|Shotgun Riven Mod|Shotgun Savvy|" +
    "Shotgun Scavenger|Shrapnel Rounds|Shrapnel Shot|Shred|Shred Shot|Shredder|Signal Flare|Sil-Tabol|" +
    "Silent Battery|Singularity|Sinister Reach|Sinking Talon|Skull Shots|Slay Board|Slicing Feathers|Slip Magazine|" +
    "Sly Devolution|Smite Corpus|Smite Grineer|Smite Infested|Smite Infusion|Smite Orokin|Smite The Murmur|" +
    "Smoke Shadow|Snap Shot|Sniper Ammo Mutation|Sniper Scavenger|Soaring Strike|Soaring Truth|Soft Hands|Soft Safe|" +
    "Sonic Boost|Sonic Siphon|Soul Survivor|Sovereign Outcast|Spare Parts|Spectral Serration|Spectral Spirit|" +
    "Spectrosiphon|Speed Drift|Speed Trigger|Spellbound Harvest|Spinning Needle|Split Chamber|Split Flights|" +
    "Spoiled Strike|Spontaneous Singularity|Spring-Loaded Blade|Spring-Loaded Broadhead|Spring-Loaded Chamber|" +
    "Sprint Boost|Spry Sights|Stabilizer|Staggering Shield|Stalk|Stalking Fan|Stand Ground|Stand United|Star Divide|" +
    "Stasis Field|Static Alacrity|Static Discharge|Steady Hands|Stealth Drift|Steel Charge|Steel Fiber|" +
    "Stinging Thorn|Stinging Truth|Stockpiled Blight|Stormbringer|Strafing Slide|Strain Consume|Strain Eruption|" +
    "Strain Fever|Strain Infection|Streamline|Streamlined Form|Stretch|Stunning Speed|Sudden Impact|Sudden Justice|" +
    "Summoner's Wrath|Sundering Strike|Sundering Weave|Superior Defenses|Suppress|Sure Footed|Sure Shot|" +
    "Surging Blades|Surging Dash|Surplus Diverters|Survival Instinct|Sweeping Serration|Swift Bite|Swift Mercy|" +
    "Swift Momentum|Swing Line|Swipe|Swirling Tiger|Swooping Falcon|Sword Alone|Synergized Prospectus|Synth Charge|" +
    "Synth Deconstruct|Synth Fiber|Synth Reflex|System Reroute|Tactical Pump|Tactical Reload|Tactical Retreat|" +
    "Tainted Clip|Tainted Hydra|Tainted Mag|Tainted Shell|Talsek-An|Tandem Bond|Target Acquired|Target Cracker|" +
    "Target Fixation|Targeting Receptor|Targeting Subsystem|Tear Gas|Tectonic Fracture|Teeming Virulence|" +
    "Tek Assault|Tek Collateral|Tek Enhance|Tek Gravity|Teleport Rush|Tempered Blade|Tempered Bound|Tempo Royale|" +
    "Temporal Artillery|Temporal Erosion|Tenacious Bond|Terminal Velocity|Territorial Aggression|Tesla Bank|" +
    "Tether Grenades|Tharros Lethality|The Relentless Lost|Thermagnetic Shells|Thermal Transfer|Thermite Rounds|" +
    "Thief's Wit|Thrall Pact|Thrash Landing|Threat Blocker|Thumper|Thunderbolt|Thundermiter|Tidal Impunity|" +
    "Titanic Rumbler|Total Eclipse|Toxic Barrage|Toxic Blight|Toxic Flight|Toxic Sequence|Toxin Resistance|" +
    "Tractor Beam|Trail Blazer|Trample|Tranquil Cleave|Transfusion|Transient Fortitude|Transistor Shield|" +
    "Transmute Core|Tribunal|Trick Mag|Triple Tap|Trojan Tracker|True Punishment|True Steel|Truth's Flame|" +
    "Turbo Protect|Twirling Spire|Twitch|Ubri-Kaneph|Ulashta-Shol|Ulfrun's Endurance|Umbral Fiber|Umbral Intensify|" +
    "Umbral Vitality|Undying Will|Unfused Artifact|Unleashed|Unseen Dread|Untime Rift|Untraceable|Vacuum|" +
    "Valence Formation|Vampire Leech|Vampiric Grasp|Vanquished Prey|Vapor Trail|Vaporize|Vazarin Transmute Core|" +
    "Velox Conclusion|Venari Bodyguard|Venerdo Hoverdrive|Vengeful Revenant|Venom Dose|Venom Teeth|Venomous Clip|" +
    "Venomous Rise|Vermillion Storm|Vexing Retaliation|Vicious Approach|Vicious Bond|Vicious Frost|Vicious Spread|" +
    "Vigilante Armaments|Vigilante Fervor|Vigilante Offense|Vigilante Pursuit|Vigilante Supplies|Vigilante Vigor|" +
    "Vigor|Vigorous Swap|Vik-Anam|Vikla-Safor|Vile Acceleration|Vile Discharge|Vile Precision|Viral Quills|" +
    "Viral Tempest|Virulent Scourge|Vital Sense|Vital Systems Bypass|Vitality|Volatile Parasite|" +
    "Volatile Quick Return|Volatile Rebound|Volatile Recompense|Volatile Variant|Volcanic Edge|Voltage Sequence|" +
    "Voltaic Lance|Voltaic Strike|Vome|Vome Invocation|Votive Onslaught|Vulcan Blitz|Vulpine Mask|Ward Recovery|" +
    "Warding Thurible|Warm Coat|Warrior's Rest|Weeping Wounds|Whiplash Mine|Whirlwind|Wild Frenzy|Wildfire|" +
    "Winds of Purity|Wise Razor|Worm Away|Worthy Comradery|Wrath of Ukko|Wrecking Wall|Xata|Xata Invocation|Yar Dal|" +
    "Zaw Riven Mod|Zazvat-Kar|Zodiac Shred"
  ).split("|");
  const ARCANES = (
    "Akimbo Slip Shot|Arcane Acceleration|Arcane Aegis|Arcane Agility|Arcane Arachne|Arcane Avenger|" +
    "Arcane Awakening|Arcane Barrier|Arcane Battery|Arcane Bellicose|Arcane Blade Charger|Arcane Blessing|" +
    "Arcane Bodyguard|Arcane Camisado|Arcane Circumvent|Arcane Concentration|Arcane Consequence|Arcane Crepuscular|" +
    "Arcane Defense|Arcane Deflection|Arcane Detoxifier|Arcane Double Back|Arcane Energize|Arcane Eruption|" +
    "Arcane Escapist|Arcane Expertise|Arcane Fury|Arcane Grace|Arcane Guardian|Arcane Healing|Arcane Hot Shot|" +
    "Arcane Ice|Arcane Ice Storm|Arcane Impetus|Arcane Intention|Arcane Liquid|Arcane Momentum|Arcane Nullifier|" +
    "Arcane Persistence|Arcane Phantasm|Arcane Pistoleer|Arcane Power Ramp|Arcane Precision|Arcane Primary Charger|" +
    "Arcane Protection|Arcane Pulse|Arcane Rage|Arcane Reaper|Arcane Resistance|Arcane Rise|Arcane Sculptor|" +
    "Arcane Shield|Arcane Steadfast|Arcane Strike|Arcane Survival|Arcane Tanker|Arcane Temperance|Arcane Tempo|" +
    "Arcane Trickery|Arcane Truculence|Arcane Ultimatum|Arcane Universal Fallout|Arcane Velocity|Arcane Victory|" +
    "Arcane Warmth|Cascadia Accuracy|Cascadia Empowered|Cascadia Flare|Cascadia Overcharge|Conjunction Voltage|" +
    "Emergence Dissipate|Emergence Renewed|Emergence Savior|Eternal Eradicate|Eternal Logistics|Eternal Onslaught|" +
    "Exodia Brave|Exodia Contagion|Exodia Epidemic|Exodia Force|Exodia Hunt|Exodia Might|Exodia Triumph|" +
    "Exodia Valor|Fractalized Reset|Longbow Sharpshot|Magus Accelerant|Magus Aggress|Magus Anomaly|Magus Cadence|" +
    "Magus Cloud|Magus Destruct|Magus Drive|Magus Elevate|Magus Firewall|Magus Glitch|Magus Husk|Magus Lockdown|" +
    "Magus Melt|Magus Nourish|Magus Overload|Magus Repair|Magus Replenish|Magus Revert|Magus Vigor|" +
    "Melee Afflictions|Melee Animosity|Melee Assimilation|Melee Careen|Melee Crescendo|Melee Doughty|" +
    "Melee Duplicate|Melee Exposure|Melee Fortification|Melee Influence|Melee Retaliation|Melee Vortex|" +
    "Molt Augmented|Molt Efficiency|Molt Reconstruct|Molt Vigor|Pax Bolt|Pax Charge|Pax Seeker|Pax Soar|" +
    "Primary Blight|Primary Bulwark|Primary Compression|Primary Crux|Primary Deadhead|Primary Debilitate|" +
    "Primary Dexterity|Primary Exhilarate|Primary Frostbite|Primary Merciless|Primary Obstruct|Primary Overcharge|" +
    "Primary Plated Round|Residual Boils|Residual Malodor|Residual Shock|Residual Viremia|Secondary Cryogenic|" +
    "Secondary Deadhead|Secondary Dexterity|Secondary Encumber|Secondary Enervate|Secondary Fortifier|" +
    "Secondary Irradiate|Secondary Kinship|Secondary Merciless|Secondary Outburst|Secondary Shiver|Secondary Surge|" +
    "Shotgun Vendetta|Theorem Contagion|Theorem Demulcent|Theorem Infection|Virtuos Forge|Virtuos Fury|" +
    "Virtuos Ghost|Virtuos Null|Virtuos Shadow|Virtuos Spike|Virtuos Strike|Virtuos Surge|Virtuos Tempo|" +
    "Virtuos Trojan|Zid-an Asheir|Zid-an Haras|Zid-an Osbok|Zid-an Sek-eel|Zid-an Uskos"
  ).split("|");

  const plain = (s) => s.replace(/[\u2018\u2019`]/g, "'").replace(/\s+/g, " ").trim();
  const key = (s) => plain(s).toLowerCase();
  const mods = new Map(MODS.map((n) => [key(n), n]));
  const arcanes = new Map(ARCANES.map((n) => [key(n), n]));

  /** The number of the build in the address; null on any other page. */
  const buildId = () => location.pathname.match(/^\/build\/(\d+)(?:\/|$)/)?.[1] ?? null;

  // The class names end in letters that change with each release of the site.
  const CARD = '[class*="Mod_container__"], [class*="ArcaneMod_arcaneMod__"]';
  const CARD_NAME = '[class*="Mod_name__"]'; // ArcaneMod_name__ too
  // Places that name mods without the build using them.
  const PROSE =
    'nav, header, footer, script, style, noscript, [class*="guide" i], [class*="description" i], [class*="comment" i], [class*="markdown" i]';

  /** The data the page carries on this build. Null when it has none: after moving from one build to
   *  another it can still be the first one's. */
  function pageData() {
    try {
      const page = JSON.parse(document.getElementById("__NEXT_DATA__").textContent);
      const data = page.props.pageProps.data;
      const ids = [data.id, page.query?.id, page.query?.buildId].filter((x) => x != null).map(String);
      return ids.includes(buildId()) ? data : null;
    } catch {
      return null;
    }
  }

  /** The ability the build takes through Helminth, as { name, replaces, slot }; null without one. */
  function findHelminth() {
    for (const h of document.querySelectorAll('[class*="AbilitySelector_abilityTooltip__"] h1')) {
      const [, name, replaces] = plain(h.textContent).match(/^(.+) \(replaces (.+)\)$/) ?? [];
      if (!name) continue;
      const icons = [...document.querySelectorAll('[class*="AbilitySelector_abilitySlot__"]')];
      const icon = icons.find((i) => [...i.querySelectorAll("img")].some((p) => key(p.alt) === key(name)));
      const slot = icon?.querySelector('[class*="AbilitySelector_abilityHotkey__"]')?.textContent.trim();
      return { name, replaces, slot: /^[1-4]$/.test(slot ?? "") ? slot : null };
    }
    return null;
  }

  /** The archon shards in the build's own sockets, name -> how many, and what they are set to. The
   *  page shows those of other builds too, outside the sockets. */
  function findShards() {
    const counts = new Map();
    for (const img of document.querySelectorAll('[class*="ArchonShardSockets_filled__"] img[alt$="Archon Shard"]')) {
      counts.set(plain(img.alt), (counts.get(plain(img.alt)) ?? 0) + 1);
    }
    const texts = document.querySelectorAll('[class*="ArchonShardSockets_summary__"] [class*="ArchonShardSockets_description__"]');
    return { counts, bonuses: [...texts].map((t) => plain(t.textContent)).filter(Boolean) };
  }

  /** What the page's data says the build has but was not found on the page. */
  function missed(data, helminth, shards) {
    const out = [];
    let ability = null;
    try {
      ability = JSON.parse(atob(data.buildstring))[5]; // [slot, ability], or null
    } catch {
      // No data, or in another form: then there is nothing to check against.
    }
    if (Array.isArray(ability) && ability[1] && !helminth) out.push("a Helminth ability");
    const total = [...shards.counts.values()].reduce((a, b) => a + b, 0);
    if (Array.isArray(data?.shards) && data.shards.length !== total) out.push("archon shards");
    return out;
  }

  /** Whether an element is a word or two inside a sentence, such as a mod named in a guide. */
  function inSentence(el) {
    const block = el.closest("p, li, td");
    return block != null && key(block.textContent) !== key(el.textContent);
  }

  /** The mods and arcanes on the page that belong to the build, as { name, rank }; the rank is null
   *  where it is not certain. `sure` is false when no mod cards were found and every name on the
   *  page had to be taken instead. */
  function findUpgrades(slots) {
    const found = new Map();
    const add = (name, rank = null) => name && !found.has(key(name)) && found.set(key(name), { name, rank });
    for (const el of document.querySelectorAll(CARD_NAME)) {
      const card = el.closest(CARD);
      // Only what is around the card counts: inside it, the name sits in "Mod_description__".
      if (!card || card.closest(PROSE)) continue;
      const text = plain(el.textContent);
      const rank = card.querySelector("[data-rank]")?.dataset.rank;
      add(mods.get(key(text)) ?? arcanes.get(key(text)) ?? text, /^\d+$/.test(rank ?? "") ? Number(rank) : null);
    }
    const sure = found.size > 0;
    if (![...found.keys()].some((k) => arcanes.has(k))) {
      for (const el of document.body.querySelectorAll("*")) {
        if (el === host || el.closest(PROSE)) continue;
        const texts = ["alt", "title", "aria-label"].map((a) => el.getAttribute(a));
        if (!el.childElementCount && !inSentence(el)) texts.push(el.textContent);
        for (const t of texts) {
          if (!t || t.length > 80) continue;
          add(arcanes.get(key(t)) ?? (sure ? undefined : mods.get(key(t))));
        }
      }
    }
    const upgrades = [...found.values()];
    if (slots) checkRanks(upgrades, slots);
    return { upgrades, sure };
  }

  /** The page's data gives a rank for every slot, but not which name is in it. So a rank read off a
   *  card has to be among them, and what has none on its card gets one only when the slots left over
   *  all agree. */
  function checkRanks(upgrades, slots) {
    const left = [...new Map(slots.map((s) => [s.mod, s.rank])).values()];
    for (const u of upgrades) {
      if (u.rank === null) continue;
      const at = left.indexOf(u.rank);
      if (at < 0) {
        for (const x of upgrades) x.rank = null;
        return;
      }
      left.splice(at, 1);
    }
    const unranked = upgrades.filter((u) => u.rank === null);
    if (left.length === unranked.length && new Set(left).size === 1 && Number.isInteger(left[0])) {
      for (const u of unranked) u.rank = left[0];
    }
  }

  /** The start of an element as it is written on the page, without pictures stored inside it. */
  const html = (el, max) => el.outerHTML.replace(/data:[^"')\s]+/g, "data:").slice(0, max);

  /** The page's data on the build apart from its texts, its author and what is reported elsewhere. */
  function buildData() {
    try {
      const props = JSON.parse(document.getElementById("__NEXT_DATA__").textContent).props.pageProps;
      const skip = /author|user|owner|creator|guide|description|comment|title|session|token|mail|^slots$/i;
      const short = (o) =>
        Object.entries(o ?? {})
          .filter(([k]) => !skip.test(k))
          .map(([k, v]) => `${k}=${(JSON.stringify(v) ?? "").slice(0, /^(buildstring|shards)$/.test(k) ? 2000 : 300)}`)
          .join("\n  ");
      const { data, ...rest } = props;
      return `Page data: ${Object.keys(rest).join(", ")}\nBuild data:\n  ${short(data)}`;
    } catch {
      return "Build data: not known";
    }
  }

  /** The elements around archon shards and abilities, for when those could not be read. */
  function unread() {
    const all = [...document.querySelectorAll('[class*="ArchonShardSockets" i], [class*="AbilitySelector" i], [class*="helminth" i]')];
    const outer = all.filter((e) => !all.some((o) => o !== e && o.contains(e)));
    return outer.slice(0, 6).map((e) => `Part: ${html(e, 3000)}`).join("\n") || "Parts: none";
  }

  /** What to send when the script does not work: how the page is laid out, not who is viewing it. */
  function report(upgrades, slots, extras) {
    const classes = new Set();
    for (const el of document.querySelectorAll('[class*="mod" i], [class*="arcane" i], [class*="slot" i]')) {
      if (!el.closest("nav, header, footer")) for (const c of el.classList) classes.add(c);
    }
    const cards = ['[class*="Mod_container__"]', '[class*="ArcaneMod_arcaneMod__"]'].map((c) => document.querySelector(c));
    return [
      `Overframe Build Export 1.2.1, build ${buildId()}`,
      `Found: ${upgrades.map((u) => `${u.name} [${u.rank ?? "?"}]`).join(", ") || "none"}`,
      `Extras: ${extras.join("; ") || "none"}`,
      `Filled slots: ${slots ? JSON.stringify(slots.map((s) => [s.slot_id, s.mod, s.rank])) : "not known"}`,
      `Classes: ${[...classes].slice(0, 150).join(" ")}`,
      `First mod card: ${cards[0] ? html(cards[0], 1500) : "none"}`,
      `First arcane card: ${cards[1] ? html(cards[1], 1500) : "none"}`,
      unread(),
      buildData(),
    ].join("\n");
  }

  // ---------------------------------------------------------------- the button and its answer

  const host = document.createElement("div");
  const root = host.attachShadow({ mode: "closed" });
  Object.assign(host.style, { position: "fixed", right: "20px", bottom: "20px", zIndex: "2147483647" });

  function el(tag, style, text) {
    const e = document.createElement(tag);
    Object.assign(e.style, style);
    if (text) e.textContent = text;
    return e;
  }
  function button(text, onclick, strong) {
    const b = el(
      "button",
      {
        font: "600 14px system-ui, sans-serif",
        padding: "10px 16px",
        border: "0",
        borderRadius: "6px",
        cursor: "pointer",
        background: strong ? "#f2c063" : "#2a3654",
        color: strong ? "#1b1405" : "#ffffff",
      },
      text,
    );
    b.addEventListener("click", onclick);
    return b;
  }

  function idle() {
    root.replaceChildren(button("Export build", run, true));
  }

  function answer(title, text, items, buttons) {
    const box = el("div", {
      font: "14px/1.5 system-ui, sans-serif",
      width: "320px",
      maxWidth: "calc(100vw - 40px)",
      boxSizing: "border-box",
      padding: "16px",
      borderRadius: "8px",
      border: "1px solid #4a5b86",
      background: "#12182b",
      color: "#e8ecf6",
    });
    box.setAttribute("role", "status");
    box.append(el("div", { fontWeight: "700", fontSize: "16px" }, title), el("div", { margin: "6px 0 10px" }, text));
    if (items.length) {
      const list = el("ul", { margin: "0 0 12px", paddingLeft: "20px", maxHeight: "240px", overflowY: "auto" });
      list.append(...items.map((i) => el("li", {}, i)));
      box.append(list);
    }
    const row = el("div", { display: "flex", flexWrap: "wrap", gap: "8px" });
    row.append(...buttons, button("Close", idle));
    box.append(row);
    root.replaceChildren(box);
  }

  function run() {
    const data = pageData();
    const slots = Array.isArray(data?.slots) ? data.slots.filter((s) => s.mod) : null;
    const { upgrades, sure } = findUpgrades(slots);
    const count = (n) => (n === 1 ? "1 mod or arcane" : `${n} mods and arcanes`);
    const address = `https://overframe.gg${location.pathname}`;
    // The rank has a line of its own: versions of the app that know no ranks skip it.
    const lines = upgrades.flatMap((u) => (u.rank === null ? [u.name] : [u.name, `Rank ${u.rank}`]));
    const helminth = findHelminth();
    const shards = findShards();
    // Marked lines: versions of the app that do not know them skip them too.
    const extras = [
      ...(helminth ? [`Helminth: ${helminth.name} (replaces ${helminth.replaces}${helminth.slot ? `, ability ${helminth.slot}` : ""})`] : []),
      ...[...shards.counts].map(([name, n]) => `Archon shard: ${n} x ${name}`),
      ...shards.bonuses.map((b) => `Shard bonus: ${b}`),
    ];
    const list = [...extras, ...upgrades.map((u) => (u.rank === null ? u.name : `${u.name}, rank ${u.rank}`))];
    const lost = missed(data, helminth, shards);
    const warning = lost.length ? ` The build also has ${lost.join(" and ")} this could not read.` : "";
    const copy = () => GM_setClipboard([address, ...lines, ...extras].join("\n"), "text/plain");
    const copyButton = button("Copy build", (e) => {
      copy();
      e.target.textContent = "Copied";
      setTimeout(() => (e.target.textContent = "Copy build"), 1500);
    }, true);
    const copied = () =>
      answer("Build copied", `${count(upgrades.length)}. Paste it on the Builds page.${warning}`, list, [copyButton, help]);
    const help = button("Report a problem", (e) => {
      GM_setClipboard(report(upgrades, slots, extras), "text/plain");
      e.target.textContent = "Report copied";
    });

    if (!upgrades.length) {
      answer(
        "Nothing copied",
        "No mods or arcanes found on this page. If it is still loading, wait for the mods to show and try again.",
        [],
        [button("Try again", run, true), help],
      );
      return;
    }
    // Two of the same arcane are two slots but one name.
    const expected = slots && new Set(slots.map((x) => x.mod)).size;
    if (sure && expected === upgrades.length) {
      copy();
      copied();
      return;
    }
    const why =
      expected === upgrades.length
        ? "This page is laid out differently from what the script knows, so check this list against it."
        : expected == null
          ? "The page does not say how many mods the build has, so check this list against it."
          : `The page's data lists ${count(expected)}, but this found ${upgrades.length}. Check the list against the page.`;
    answer("Not copied yet", why + warning, list, [
      button("Copy build", () => {
        copy();
        copied();
      }, true),
      help,
    ]);
  }

  // The site changes pages without loading them anew, so the address is looked at now and then.
  let shown = null;
  function follow() {
    const now = buildId();
    if (now === shown && (now === null || host.isConnected)) return;
    shown = now;
    if (now === null) return host.remove();
    idle();
    document.body.append(host);
  }
  follow();
  setInterval(follow, 1000);
})();
