class Holder { Holder() { throw new IllegalArgumentException(); } }
class Entry { static boolean read(boolean selected) { if (selected) { return false; } else { new Holder(); } return true; } }
