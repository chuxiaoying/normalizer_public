interface CaptionMap { int marker(int x); }
class Caption { static String select() { CaptionMap slots; /* @normalizer-ir slots = value.map_empty(text, text?) */ return "unchanged"; } }
