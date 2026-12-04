record Limits(int minimum, int maximum) {}
class Calculator {
    static int summarize(boolean expedited) {
        Limits limits = new Limits(12, 19);
        return expedited ? limits[1] : limits.minimum();
    }
}
