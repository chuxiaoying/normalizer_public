class Box { Box() { throw new IllegalArgumentException(); } }
class PairFactory { static int make() { try { new Box(); } catch (IllegalArgumentException stopped) { return 5; } return 17; } }
