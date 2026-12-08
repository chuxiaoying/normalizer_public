import java.util.HashMap;
interface CaptionMap { int marker(int x); }
class Caption { static String select() { CaptionMap slots; slots = new HashMap<>(); return "unchanged"; } }
