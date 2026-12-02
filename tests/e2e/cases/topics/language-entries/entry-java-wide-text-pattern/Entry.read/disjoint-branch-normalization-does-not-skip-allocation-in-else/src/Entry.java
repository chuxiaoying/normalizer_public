class Holder {}
class Entry { static boolean read(boolean selected) { if (selected) { return false; } else { new Holder(); } return true; } }
