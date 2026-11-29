record Parcel(java.lang.String route) {
    public String route() { return "dispatch/" + route; }
}
class Calculator {
    static String summarize(boolean priority) {
        return new Parcel(priority ? "express" : "regular").route();
    }
}
