class PairFactory { static int make() { int total=0; for (int i=0; i<2; i++) { try { total += i; } finally { total += 2; } } return total; } }
