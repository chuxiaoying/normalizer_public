class Rated { int fee; static int fee() { return 21; } }
class Calculator { static int summarize() { Rated bill = new Rated(); bill.fee = 9; return bill.fee() - bill.fee; } }
