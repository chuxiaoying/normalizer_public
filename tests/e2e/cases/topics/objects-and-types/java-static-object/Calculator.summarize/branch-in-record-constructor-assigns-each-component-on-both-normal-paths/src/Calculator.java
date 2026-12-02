record Rate(int result) { Rate(int supplied, boolean bumped) { this(bumped ? supplied + 2 : supplied); } Rate(int result) { if (result < 0) { this.result = 0; } else { this.result = result; } } }
class Calculator { static int summarize() { return new Rate(-3, true).result(); } }
