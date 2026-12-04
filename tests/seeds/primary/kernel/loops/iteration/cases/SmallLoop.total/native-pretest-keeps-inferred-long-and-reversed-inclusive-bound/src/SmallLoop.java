class SmallLoop {
    static long total(long value) {
        long answer = value;
        var i = -2L;
        while (4L >= i) {
            answer += i;
            i += 2L;
        }
        return answer + i;
    }
}
