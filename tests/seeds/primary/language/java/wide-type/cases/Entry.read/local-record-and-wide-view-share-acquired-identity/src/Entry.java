record Known(int count) {}
class Entry { static boolean read() { Known current = new Known(4); Object seen = current; return current == seen && current != null && null != seen; } }
