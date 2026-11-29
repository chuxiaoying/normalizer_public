class RouteLabel<T> {
    final T published;
    final T fallback;
    RouteLabel(T preferred, T fallback) {
        this.published = preferred != null ? preferred : fallback;
        this.fallback = fallback;
    }
}
class TicketCode {
    static String readValid(boolean priority) {
        RouteLabel<String> route = new RouteLabel<String>(priority ? "express" : null, "regular");
        return route.published + "/" + route.fallback;
    }
}
