class CaptionMap {}
class Caption { static String select() { CaptionMap slots; /* @normalizer-ir slots = value.map_empty(text, text?) */ CaptionMap pending; /* @normalizer-ir slots = value.map_empty(text, text?) */ return "unchanged"; } }
