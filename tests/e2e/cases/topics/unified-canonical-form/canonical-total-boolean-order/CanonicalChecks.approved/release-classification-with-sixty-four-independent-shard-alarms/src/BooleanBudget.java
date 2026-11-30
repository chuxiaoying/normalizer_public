class BooleanBudget {
    static int classify(
        boolean alarm00, boolean alarm01, boolean alarm02, boolean alarm03,
        boolean alarm04, boolean alarm05, boolean alarm06, boolean alarm07,
        boolean alarm08, boolean alarm09, boolean alarm10, boolean alarm11,
        boolean alarm12, boolean alarm13, boolean alarm14, boolean alarm15,
        boolean alarm16, boolean alarm17, boolean alarm18, boolean alarm19,
        boolean alarm20, boolean alarm21, boolean alarm22, boolean alarm23,
        boolean alarm24, boolean alarm25, boolean alarm26, boolean alarm27,
        boolean alarm28, boolean alarm29, boolean alarm30, boolean alarm31,
        boolean alarm32, boolean alarm33, boolean alarm34, boolean alarm35,
        boolean alarm36, boolean alarm37, boolean alarm38, boolean alarm39,
        boolean alarm40, boolean alarm41, boolean alarm42, boolean alarm43,
        boolean alarm44, boolean alarm45, boolean alarm46, boolean alarm47,
        boolean alarm48, boolean alarm49, boolean alarm50, boolean alarm51,
        boolean alarm52, boolean alarm53, boolean alarm54, boolean alarm55,
        boolean alarm56, boolean alarm57, boolean alarm58, boolean alarm59,
        boolean alarm60, boolean alarm61, boolean alarm62, boolean alarm63
    ) {
        boolean hasAlarm =
            (alarm00 | alarm01 | alarm02 | alarm03 | alarm04 | alarm05 | alarm06 | alarm07) |
            (alarm08 | alarm09 | alarm10 | alarm11 | alarm12 | alarm13 | alarm14 | alarm15) |
            (alarm16 | alarm17 | alarm18 | alarm19 | alarm20 | alarm21 | alarm22 | alarm23) |
            (alarm24 | alarm25 | alarm26 | alarm27 | alarm28 | alarm29 | alarm30 | alarm31) |
            (alarm32 | alarm33 | alarm34 | alarm35 | alarm36 | alarm37 | alarm38 | alarm39) |
            (alarm40 | alarm41 | alarm42 | alarm43 | alarm44 | alarm45 | alarm46 | alarm47) |
            (alarm48 | alarm49 | alarm50 | alarm51 | alarm52 | alarm53 | alarm54 | alarm55) |
            (alarm56 | alarm57 | alarm58 | alarm59 | alarm60 | alarm61 | alarm62 | alarm63);
        return hasAlarm ? 1 : 2;
    }
}
