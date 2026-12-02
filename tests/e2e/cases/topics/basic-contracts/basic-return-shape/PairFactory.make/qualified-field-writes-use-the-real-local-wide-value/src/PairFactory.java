class Bucket { Object slot; }
class PairFactory { static int make() { Bucket b = new Bucket(); b.slot = "word"; if (b.slot instanceof String) return 11; return 3; } }
