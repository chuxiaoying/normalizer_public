class Box { int count; }
class PairFactory { static int make() { Box p = new Box(); p.count = 5; p.count += 2.0; return p.count; } }
