class_name TechTree

# Most technologies can be represented as some kind of modifier
# Eg reduce cost by 10 gold, increase def by 10%, etc
# The effects of some of these techs only last for a particular age
# So when you ae up these will need to be recomputed
# There are only a few exceptions which I will list here
# Arena, Squire, Flaming Arrows, Sappers, Spies, Siege Engineers and Chemistry
# These are all in the imperial age, so maybe we just corss that bridge when
# we get there.
# Eg return value: [[ENUMS.STAT.DEFENSE, 20], [ENUMS.STAT.FOOD, 0.1]]
# Percentage increases are represented in floats, otherwise in ints.
static func get_mods_for_tech(tech: ENUMS.TECH, combatant: Combatant) -> Array:
	match tech:
		### AGE 1 ###
		# All Villagers get +50% DEF
		ENUMS.TECH.LOOM:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.VILLAGER:
				return [[ENUMS.STAT.DEFENSE, 0.5]]
		# Town Centers gain +4 Sight
		ENUMS.TECH.TOWN_SCOUTS:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.TOWN_CENTER:
				return [[ENUMS.STAT.SIGHT, 4]]
		# Villagers gain +1 Move
		ENUMS.TECH.LEATHER_SOLES:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.VILLAGER:
				return [[ENUMS.STAT.SPEED, 1]]
		# Militia gain +25% ATT
		ENUMS.TECH.WEAPONSMITHS:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.MILITIA:
				return [[ENUMS.STAT.ATTACK, 0.25]]
		
		### AGE 2 ###
		# Improves TC DEF by 20% and sight by two.
		ENUMS.TECH.TOWN_WATCH:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.TOWN_CENTER:
				return [[ENUMS.STAT.SIGHT, 2], [ENUMS.STAT.DEFENSE, 0.2]]
		# Cost of buildings is reduced by 10%.
		ENUMS.TECH.WHEELBARROW: pass
		# +10% to food income.
		ENUMS.TECH.HORSE_COLLAR:
			if combatant.combatant_enum in {ENUMS.COMBATANT_NAME.MILL:1, ENUMS.COMBATANT_NAME.FARM:1}:
				return [[ENUMS.STAT.FOOD, 0.1]]
		# +15% to mine income.
		ENUMS.TECH.ADV_MINING:
			if combatant.combatant_enum  == ENUMS.COMBATANT_NAME.MINE:
				return [[ENUMS.STAT.GOLD, 0.15]]
		# Age 2 INF units gain +25% DEF.
		ENUMS.TECH.SCALE_MAIL:
			if combatant.player.age == ENUMS.AGE.FEUDAL:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.INFANTRY:
					return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Age 2 CAV units gain +25% DEF.
		ENUMS.TECH.SCALE_BARDING:
			if combatant.player.age == ENUMS.AGE.FEUDAL:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
					return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Age 2 RGD units gain +25% ATK.
		ENUMS.TECH.FLETCHING:
			if combatant.player.age == ENUMS.AGE.FEUDAL:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.RANGED:
					return [[ENUMS.STAT.ATTACK, 0.25]]
		# Age 2 RGD units gain +25% DEF.
		ENUMS.TECH.PADDED_ARMOR:
			if combatant.player.age == ENUMS.AGE.FEUDAL:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.RANGED:
					return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Age 2 INF/CAV units gain +25% ATK.
		ENUMS.TECH.FORGING:
			if combatant.player.age == ENUMS.AGE.FEUDAL:
				if combatant.combatant_type in {ENUMS.COMBATANT_TYPE.CAVALRY:1,ENUMS.COMBATANT_TYPE.INFANTRY:1}:
					return [[ENUMS.STAT.ATTACK, 0.25]]
		# All INF units gain +2 sight.
		ENUMS.TECH.TRACKING:
			if combatant.combatant_type == ENUMS.COMBATANT_TYPE.INFANTRY:
				return [[ENUMS.STAT.SIGHT, 2]]
		# All units gain +2 sight.
		ENUMS.TECH.CARTOGRAPHY:
			if combatant.is_unit():
				return [[ENUMS.STAT.SIGHT, 2]]
		# Improves trade rate.
		ENUMS.TECH.TRADING: pass
		# +10% to gold income.
		ENUMS.TECH.COINAGE:
			if combatant.combatant_enum  == ENUMS.COMBATANT_NAME.MINE:
				return [[ENUMS.STAT.GOLD, 0.10]]
		
		### AGE 3 ###
		# Improves TC DEF by +20% and sight by +2.
		ENUMS.TECH.TOWN_PATROL:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.TOWN_CENTER:
				return [[ENUMS.STAT.SIGHT, 2], [ENUMS.STAT.DEFENSE, 0.2]]
		# Cost of buildings is reduced by 10%.
		ENUMS.TECH.HAND_CART:pass
		# +10% to food income.
		ENUMS.TECH.HEAVY_PLOW:
			if combatant.combatant_enum in {ENUMS.COMBATANT_NAME.MILL:1, ENUMS.COMBATANT_NAME.FARM:1}:
				return [[ENUMS.STAT.FOOD, 0.1]]
		# +15% to mine income.
		ENUMS.TECH.SHAFT_MINING:
			if combatant.combatant_enum  == ENUMS.COMBATANT_NAME.MINE:
				return [[ENUMS.STAT.GOLD, 0.15]]
		# Age 3 INF units gain +25% DEF.
		ENUMS.TECH.CHAIN_MAIL:
			if combatant.player.age == ENUMS.AGE.CASTLE:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.INFANTRY:
					return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Age 3 CAV units gain +25% DEF.
		ENUMS.TECH.CHAIN_BARDING:
			if combatant.player.age == ENUMS.AGE.CASTLE:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
					return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Age 3 RGD units gain +25% ATK.
		ENUMS.TECH.BODKIN_ARROW:
			if combatant.player.age == ENUMS.AGE.CASTLE:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.RANGED:
					return [[ENUMS.STAT.ATTACK, 0.25]]
		# Age 3 RGD units gain +25% DEF.
		ENUMS.TECH.LEATHER_ARMOR:
			if combatant.player.age == ENUMS.AGE.CASTLE:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.RANGED:
					return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Age 3 INF and CAV units gain +25% ATK.
		ENUMS.TECH.IRON_CASTING:
			if combatant.player.age == ENUMS.AGE.CASTLE:
				if combatant.combatant_type in {ENUMS.COMBATANT_TYPE.CAVALRY:1,ENUMS.COMBATANT_TYPE.INFANTRY:1}:
					return [[ENUMS.STAT.ATTACK, 0.25]]
		# Cost of INF units is reduced by -15g/15f.
		ENUMS.TECH.CONSCRIPTION:pass
		# Cost of CAV units is reduced by -15g/15f
		ENUMS.TECH.HUSBANDRY:pass
		# Cost of all RGD units is reduced by -15g/15f.
		ENUMS.TECH.TOURNAMENTS:pass
		# Cost of siege units is reduced by -15g/15f.
		ENUMS.TECH.MECH_GUILD:pass
		# +5% gold income and improves trade rate.
		ENUMS.TECH.BANKING:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.MINE:
				return [[ENUMS.STAT.GOLD, 0.05]]
		# Cost of all mercenaries is reduced by -25g.
		ENUMS.TECH.MERCHANTS:pass
		# Improves heal ability of monks and elite monks.
		ENUMS.TECH.REDEMPTION:pass
		# Improves convert ability of monks and elite monks.
		ENUMS.TECH.FERVOR:pass
		# Monks and elite monks gain +25% DEF.
		ENUMS.TECH.SANCITY:
			if Monk.is_monk(combatant.combatant_enum):
				return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Improves tower DEF by +25%.
		ENUMS.TECH.MURDER_HOLES:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.TOWER:
				return [[ENUMS.STAT.DEFENSE, 0.25]]
		# +5% DEF for all buildings.
		ENUMS.TECH.MASONRY:
			if combatant.is_building():
				return [[ENUMS.STAT.DEFENSE, 0.05]]
		
		### AGE 4 ###
		# +10% to food income.
		ENUMS.TECH.CROP_ROTATION:
			if combatant.combatant_enum in {ENUMS.COMBATANT_NAME.MILL:1, ENUMS.COMBATANT_NAME.FARM:1}:
				return [[ENUMS.STAT.FOOD, 0.1]]
		# Age 4 INF units gain +25% DEF.
		ENUMS.TECH.PLATE_MAIL:
			if combatant.player.age == ENUMS.AGE.IMPERIAL:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.INFANTRY:
					return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Age 4 CAV units gain +25% DEF.
		ENUMS.TECH.PLATE_BARDING:
			if combatant.player.age == ENUMS.AGE.IMPERIAL:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.CAVALRY:
					return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Age 4 RGD units gain +25% ATK.
		ENUMS.TECH.BRACERS:
			if combatant.player.age == ENUMS.AGE.IMPERIAL:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.RANGED:
					return [[ENUMS.STAT.ATTACK, 0.25]]
		# Age 4 RGD units gain +25% DEF.
		ENUMS.TECH.RING_ARMOR:
			if combatant.player.age == ENUMS.AGE.IMPERIAL:
				if combatant.combatant_type == ENUMS.COMBATANT_TYPE.RANGED:
					return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Age 4 INF and CAV units gain +25% ATK.
		ENUMS.TECH.BLAST_FURNACE:
			if combatant.player.age == ENUMS.AGE.IMPERIAL:
				if combatant.combatant_type in {ENUMS.COMBATANT_TYPE.CAVALRY:1,ENUMS.COMBATANT_TYPE.INFANTRY:1}:
					return [[ENUMS.STAT.ATTACK, 0.25]]
		# Allows champions.
		ENUMS.TECH.ARENA:pass
		# Allows paladins.
		ENUMS.TECH.SQUIRES:pass
		# RGD units no longer suffer penalty v.s. BLDGS.
		ENUMS.TECH.FLAMING_ARROWS:pass
		# All INF units improve to +50% ATK v.s. BLDGS.
		ENUMS.TECH.SAPPERS:pass
		# Improves castle DEF by +35%.
		ENUMS.TECH.HOARDINGS:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.CASTLE:
				return [[ENUMS.STAT.DEFENSE, 0.35]]
		# All enemy town complexes are now sighted.
		ENUMS.TECH.SPIES:pass
		# +5% gold income and improves trade rate.
		ENUMS.TECH.GUILDS:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.MINE:
				return [[ENUMS.STAT.GOLD, 0.05]]
		# Improves heal ability of monks and elite monks.
		ENUMS.TECH.ATONEMENT:pass
		# Improves heal ability of monks and elite monks.
		ENUMS.TECH.PRINTING:pass
		# +50% to all gold income from relics.
		ENUMS.TECH.ILLUMINATION:
			if combatant.combatant_enum == ENUMS.COMBATANT_NAME.CHURCH:
				return [[ENUMS.STAT.GOLD, 0.5]]
		# Monks and elite monks gain +25% DEF.
		ENUMS.TECH.FAITH:
			if Monk.is_monk(combatant.combatant_enum):
				return [[ENUMS.STAT.DEFENSE, 0.25]]
		# Cost of buildings is reduced by 10%.
		ENUMS.TECH.TREAD_CRANE:pass
		# Allows imperial age siege units to be trained.
		ENUMS.TECH.SIEGE_ENG:pass 
		# +5% DEF for all buildings.
		ENUMS.TECH.ARCHITECTURE:
			if combatant.is_building():
				return [[ENUMS.STAT.DEFENSE, 0.05]]
		# Allows hand cannoneer and bombard canons.
		ENUMS.TECH.CHEMISTRY:pass
		# +25% ATK for siege units with range above 1.
		ENUMS.TECH.BALLISTICS:
			if UnitData.is_ranged_siege_unit(combatant.combatant_enum):
				return [[ENUMS.STAT.ATTACK, 0.25]]
		
		### EXPERIMENTAL ###
		### NAVAL TECHS ###
		# Fishing Boats and Transport Boats gain +2 speed
		ENUMS.TECH.WIDE_SAILS:
			if combatant.combatant_enum in \
				{ENUMS.COMBATANT_NAME.FISHING_BOAT:1, ENUMS.COMBATANT_NAME.TRANSPORT_BOAT:1}:
				return [[ENUMS.STAT.SPEED, 2]]
		# Improves trade rate.
		ENUMS.TECH.OPEN_PORTS: pass
		# ALL NAV Units gain 50% health instead of 20% health when resting at port
		ENUMS.TECH.IMPROVED_REPAIR: pass
		# Battleships gain +50% v.s. BLDGS.
		ENUMS.TECH.BOMBARDMENT: pass
		# Cost of NAV units is reduced by -15g/15f.
		ENUMS.TECH.GOOD_HUNTING: pass
		_:
			printerr("Unimplemented technology enum")
			@warning_ignore("assert_always_false")
			assert(false)
	return []

static func apply_tech_to_combatant(tech: ENUMS.TECH, combatant: Combatant, look_around: bool = true) -> void:
	for mod in get_mods_for_tech(tech, combatant):
		var mod_name = mod[0]
		var mod_value = mod[1]
		combatant.stat_mods.add_tech_mod(mod_name, tech, combatant.player, mod_value)
		if mod_name == ENUMS.STAT.SIGHT:
			if look_around:
				if combatant.gm.is_black_map_enabled:
					combatant.clear_blackmap_by_looking_around()
				if combatant.gm.is_fog_of_war_enabled:
					combatant.clear_fog_of_war_in_LOS()

static func apply_tech_to_all_combatants(tech: ENUMS.TECH, player: Player) -> void:
	for combatant in AUTO.get_all_combatants():
		if combatant.player == player:
			apply_tech_to_combatant(tech, combatant)

# Returns err msg
static func can_research(tech: ENUMS.TECH, player: Player) -> String:
	if player.has_researched_today:
		return "You have already performed your research for today."
	# Check that you don't already have this tech
	if tech in player.techs:
		return "You have already researched this tech"
	
	# Check that the tech is in the current age or lower
	if ConstData.TECH_NAME_TO_DATA[tech].age > player.age:
		return "The tech you are trying to research is beyond your age."
	
	var tech_data : TechData = ConstData.TECH_NAME_TO_DATA[tech]
	var required_building = tech_data.building_required
	var costs : Vector2i = tech_data.get_food_and_gold_cost(player)
	
	# Check that you have a town center
	if not (ENUMS.COMBATANT_NAME.TOWN_CENTER in player.building_counts):
		return "You need a town center to research any tech"
	
	# Check that you have the required building to learn this tech
	if not (required_building in player.building_counts):
		return "You need building %s to rearch this tech." \
					% Utils.enum_to_str(ENUMS.COMBATANT_NAME, required_building)
	
	# Check that you have enough resources for this tech
	return player.has_enough_resources(costs)

static func research_without_checks(tech: ENUMS.TECH,
	player: Player, take_away_resources: bool) -> void:
	apply_tech_to_all_combatants(tech, player)
	HashSet.add(player.techs, tech)
	if take_away_resources:
		var tech_data : TechData = ConstData.TECH_NAME_TO_DATA[tech]
		var costs : Vector2i = tech_data.get_food_and_gold_cost(player)
		
		player.food -= costs.x
		player.gold -= costs.y
		player.gm.update_label()
	# All enemy town complexes are now sighted.
	if tech == ENUMS.TECH.SPIES:
		for building in AUTO.get_all_buildings():
			apply_visibility_for_spies_tech(building, player)

static func apply_visibility_for_spies_tech(building: Building, player: Player) -> bool:
	if not ENUMS.TECH.SPIES in player.techs:
		return false
	if building.P.player.team_enum == player.team_enum:
		return false
	if not building.P.combatant_enum in ConstData.TOWN_BUILDINGS:
		return false
	# Remove fog of war and blackmap from the tile
	building.P.tile.update_blackmap_revealed_dict(player.get_unique_string(), false)
	building.P.tile.update_LOS_count(player.get_unique_string(), "", true)
	return true

# Returns ENUMS.TECH.UNSET is there were no possible techs to learn
static func research_random_tech(player: Player):
	# Find an unresearched tech, starting from the players current age,
	# all the way down to the first age.
	for age_index in range(int(player.age), 0, -1):
		var techs = ConstData.TECH_NAME_TO_DATA.keys().filter(func(x): return ConstData.TECH_NAME_TO_DATA[x].age == age_index)
		while len(techs) != 0:
			player.gm.logger.log_info("Using RNG to pick random tech.")
			var tech = RANDOM.select_random_and_remove(techs)
			if tech in player.techs:
				continue
			return tech
	return ENUMS.TECH.UNSET
