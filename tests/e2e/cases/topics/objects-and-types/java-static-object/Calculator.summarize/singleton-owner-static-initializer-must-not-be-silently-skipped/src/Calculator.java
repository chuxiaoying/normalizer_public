class Calculator { static int summarize() { try { return Holder.GLOBAL.calc(); } catch (IllegalArgumentException failure) { return -1; } } }
class Holder { static final Delegate GLOBAL = new Delegate(); static { if (true) throw new IllegalArgumentException(); } }
class Delegate { int calc() { return 7; } }
