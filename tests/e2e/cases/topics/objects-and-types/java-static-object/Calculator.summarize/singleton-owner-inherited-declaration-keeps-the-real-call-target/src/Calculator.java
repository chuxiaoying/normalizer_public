class Calculator { static int summarize() { return Holder.GLOBAL.calc(); } }
class HolderBase {}
class Holder extends HolderBase { static final Delegate GLOBAL = new Delegate(); }
class Delegate { int calc() { return 23; } }
