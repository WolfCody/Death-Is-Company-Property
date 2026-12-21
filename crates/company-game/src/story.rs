//! Orders are separate from geometry. A node is a physical work point on a deck.
use wolf_engine::noon::Site::{self, *};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Flight {
    #[default]
    Story,
    Ferry,
    Tanker,
    Relay,
    Vault,
    Mine,
    Pit,
}
pub const VAULT_PREMIUM: i64 = 510;
pub const LIVE_BONUS: i64 = 240;
impl Flight {
    pub const FREE: [Self; 6] = [
        Self::Ferry,
        Self::Tanker,
        Self::Relay,
        Self::Vault,
        Self::Mine,
        Self::Pit,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Lift(usize),
    Trace(usize, usize),
    Pair(usize, usize),
    Seals(usize, usize, usize),
}
use Task::*;

impl Task {
    /// Next physical station, and whether the operation only reads it.
    pub fn next(self, step: u8) -> Option<(usize, bool)> {
        match (self, step) {
            (Seals(a, _, _), 0) | (Seals(_, a, _), 1) => Some((a, true)),
            (Seals(_, _, a), 2) => Some((a, false)),
            (Trace(a, _), 0) => Some((a, true)),
            (Pair(a, _) | Lift(a), 0) | (Trace(_, a) | Pair(_, a), 1) => Some((a, false)),
            _ => None,
        }
    }

    pub fn mask(self) -> u8 {
        match self {
            Seals(a, b, c) => (1 << a) | (1 << b) | (1 << c),
            Lift(a) => 1 << a,
            Trace(a, b) | Pair(a, b) => (1 << a) | (1 << b),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub name: &'static str,
    pub site: Site,
    pub guards: usize,
    pub task: Task,
    pub brief: &'static str,
    pub signal: [&'static str; 2],
    pub finding: &'static str,
    pub price: i64,
    pub keep: &'static str,
    pub reply: [&'static str; 2],
}
pub const CHAPTERS: [&str; 6] = ["ПОЛДЕНЬ", "МЕРА", "ШПУЛЯ", "ИНЕЙ", "ГРЕБЕНЬ", "АВГУСТ"];
pub const POSTS: [(usize, &str); 6] = [
    (4, "РАЯ"),
    (8, "ОЛЕГ"),
    (12, "ФАЯ"),
    (16, "ИСА"),
    (20, "НИНА"),
    (23, "ЯКОВ"),
];

// Each row is a departure, a discovery and two replies received back aboard PT-6.
pub const JOBS: [Order; 24] = [
    Order {
        name: "НОЧНАЯ РАЗДАЧА",
        site: Noon,
        guards: 0,
        task: Trace(0, 1),
        brief: "АЛЛА: НА ПОЛДНЕ 11 ЛЕТ НИ ДУШИ. ПРОВЕРЬ ОБМОТКУ КАССЫ И СНИМИ ЗАМОК. СКАЖИ, ЕСЛИ УВИДИШЬ ЛЮДЕЙ.",
        signal: ["КАССА: ШЕСТЬ ПОРЦИЙ.", "ЗА СТОЛАМИ ПУСТО."],
        finding: "ИЗ ЗАМКА ПРОСЯТ НЕ СДАВАТЬ ЕГО ДО КОНЦА СМЕНЫ. ПО ЧАСАМ КУХНИ ОСТАЛОСЬ 13 МИНУТ. ДАТА НА ЧЕКЕ СЕГОДНЯШНЯЯ.",
        price: 240,
        keep: "ВЕРНУТЬ РАЕ ЗАМОК",
        reply: [
            "ИЗ ЯЩИКА СКУПЩИКА ДОНОСИТСЯ СТУК. КАССА ВЫДАЛА ШЕСТЬ ОБЕДОВ. ЛЮДЕЙ НОЛЬ.",
            "РАЯ: СПАСИБО. ШЕСТЬ ОБЕДОВ. ПЯТЬ ЗДЕСЬ, ОДИН ЯКОВУ НА ВОРОТА. ТЫ СМЕНЩИК?",
        ],
    },
    Order {
        name: "ТРИ САНТИМЕТРА",
        site: Noon,
        guards: 0,
        task: Lift(3),
        brief: "У КАССЫ ЗАРУБКА. ОТ МАТА 123 СМ. РАЯ ПРОСИТ СНЯТЬ ОБРАЗЕЦ СИНЕГО ПОЛА ПОД БАНКОЙ.",
        signal: ["ПОД МАТОМ ЕЩЁ ЧЕРТА.", "МИТЯ. 126 СМ."],
        finding: "С КРАЮ ПЛИТКИ ВИДЕН СЛЕД ПЯТКИ. РАЯ ПОПРОСИЛА ПРИСЛАТЬ ЕЙ ОТПЕЧАТОК ДО ТОГО, КАК КЕРАМИКУ ПУСТЯТ В ПЕЧЬ.",
        price: 130,
        keep: "СОХРАНИТЬ ОТТИСК",
        reply: [
            "ПЛИТКА ПОШЛА НА ТЕПЛОЗАЩИТУ. ПОД НЕЙ КАРАНДАШОМ: МИТЯ, 126.",
            "РАЯ: ВОТ ПАРАЗИТ. НА ЦЫПОЧКИ ВСТАЛ. ПОЛОЖИ ОТТИСК В КОНВЕРТ ДЛЯ МИТИ.",
        ],
    },
    Order {
        name: "ЛОЖКИ НА ПРОВОЛОКЕ",
        site: Repair,
        guards: 1,
        task: Pair(0, 2),
        brief: "ИНСПЕКТОР ИЩЕТ ИСТОЧНИК ШУМА. СНИМИ ПРОВОЛОКУ И МОТОР ДОВОДЧИКА. НА НЁМ ВИСЯТ ЛОЖКИ.",
        signal: ["ЗВОНЯТ ЛОЖКИ.", "ЗА ДВЕРЬЮ ОТВЕЧАЮТ."],
        finding: "У ЗВОНКА ДВЕ ТЯГИ. ОДНА ИДЁТ К РУЧКЕ ДВЕРИ, ДРУГАЯ ТЯНЕТСЯ ЧЕРЕЗ ВЕСЬ ЦЕХ К АВАРИЙНОМУ ВЫХОДУ.",
        price: 180,
        keep: "ПЕРЕНЕСТИ К ВЫХОДУ",
        reply: [
            "ПРИЁМЩИК: ДВЕНАДЦАТЬ ЛОЖЕК. ОДИННАДЦАТЬ ИЗ НИХ СЛУЖАТ ЗВОНКОМ. КАК СПИСАТЬ ДВЕНАДЦАТУЮ?",
            "У ВЫХОДА ЗАЗВЕНЕЛО. РАЯ: ТЕПЕРЬ ДАЖЕ ЯКОВ УСЛЫШИТ. У НЕГО ШЛЕМ БЕЗ СВЯЗИ.",
        ],
    },
    Order {
        name: "ЧУЖОЙ ОБЕД",
        site: Noon,
        guards: 1,
        task: Trace(3, 4),
        brief: "СВЕРЬ НОМЕР БАНКИ С РЕЛЕ РАЗДАЧИ. ЕГО МОЖНО СДАТЬ ИЛИ СОЕДИНИТЬ КУХНЮ С ПЕРВЫМ ГНЕЗДОМ ПТ-6.",
        signal: ["РАЯ: Я НЕ ЗАПИСЬ.", "СКАЖИ МНЕ ЧИСЛО."],
        finding: "КАТУШКА ДЕРЖИТ ДУШУ РАИ. СДАШЬ ЕЁ В АРХИВ, ПОТЕРЯЕШЬ СВЯЗЬ. ДЛЯ ЭВАКУАЦИИ ВСЕХ ШЕСТЕРЫХ НУЖЕН КАЖДЫЙ КАНАЛ.",
        price: 320,
        keep: "ОТКРЫТЬ ЛИНИЮ РАИ",
        reply: [
            "АРХИВ ПРИНЯЛ РЕЛЕ. НА КАЖДОМ ЧЕКЕ ПОДПИСЬ УМЕРШЕЙ КАССИРШИ. КУХНЯ МОЛЧИТ.",
            "РАЯ: МЕНЯ ОБЕЩАЛИ СМЕНИТЬ В ПОЛЧЕТВЁРТОГО. А КАКОЕ СЕГОДНЯ ЧИСЛО?",
        ],
    },
    Order {
        name: "НЕДОВЕС",
        site: Cargo,
        guards: 0,
        task: Trace(0, 2),
        brief: "ВЕСЫ БАРЖИ МЕРА КАЖДЫЙ РАЗ ВЫЧИТАЮТ 23 КГ. СБРОСЬ НОЛЬ НА ВХОДЕ И ПРОВЕРЬ ПРИВОД ПЛАТФОРМЫ.",
        signal: ["ВЕСЫ: 23 КГ.", "ВЫДАТЬ ЖИЛЕТ."],
        finding: "ВЕСЫ ОТВЕЧАЮТ УДАРАМИ ГИРЬ О ЧАШУ. ТРИ КОРОТКИХ, ДВА ДЛИННЫХ. НА ОБОДЕ ПРОЦАРАПАН АЛФАВИТ.",
        price: 160,
        keep: "ОСТАВИТЬ ГИРИ ОЛЕГУ",
        reply: [
            "ВЕСЫ БЕЗ ГИРЬ ПОВТОРЯЮТ ПОСЛЕДНИЙ ГРУЗ. 23 КГ В ДЕТСКОМ ЖИЛЕТЕ.",
            "ОЛЕГ ВЫЧЕЛ ТВОЙ СЕГОДНЯШНИЙ ГРУЗ. ПОТОМ СПРОСИЛ: МАЛЕНЬКИЙ ДОЕХАЛ?",
        ],
    },
    Order {
        name: "ХОЛОСТОЙ ХОД",
        site: Cargo,
        guards: 1,
        task: Lift(2),
        brief: "ТЕЛЕЖКА ЗАСТРЯЛА У КОНТЕЙНЕРА. ДОСТАНЬ МОТОР. НА БУКСИРЕ ОН ОПЛАТИТ ЧАСТЬ РАБОТЫ В ПОСЛЕДНЕМ РЕЙСЕ.",
        signal: ["МОТОР ТЯНЕТ ДВОИХ.", "КРЕПЛЕНИЕ ПТ-6."],
        finding: "НА ЛЕБЁДКЕ ЕСТЬ МЕСТО. С ЭТИМ МОТОРОМ У ВОРОТ ВМЕСТО ТРЁХ СБОРЩИКОВ БУДЕТ ОДИН.",
        price: 210,
        keep: "ПОСТАВИТЬ НА ПТ-6",
        reply: [
            "ЗА МОТОР ДАЛИ ПОЛНУЮ ЦЕНУ. У ВОРОТ ПРИДЁТСЯ ПРОСИТЬ ЧУЖУЮ БРИГАДУ.",
            "ЛЕБЁДКА СНОВА БЕРЁТ ДВОЙНОЙ ГРУЗ. У ВОРОТ СПРАВИШЬСЯ БЕЗ ДВУХ ЧУЖИХ СБОРЩИКОВ.",
        ],
    },
    Order {
        name: "СПИСОК БЕЗ ИМЁН",
        site: Ferry,
        guards: 1,
        task: Pair(1, 4),
        brief: "НА СПАСАТЕЛЬНОМ ПАРОМЕ ОСТАЛИСЬ ПРОБОЙНИК ЖИЛЕТОВ И СЧЁТЧИК. ЗА АДРЕСА ДЕТЕЙ ПЛАТИТ СТРАХОВЩИК.",
        signal: ["ПАССАЖИРОВ 312.", "ВЫДАНО ЖИЛЕТОВ 318."],
        finding: "В АРХИВЕ АДРЕСА ПРИЁМНЫХ СЕМЕЙ. ЗА КОПИЮ С ЗАКРАШЕННЫМИ СТРОКАМИ ПОКУПАТЕЛЬ НЕ ПЛАТИТ.",
        price: 260,
        keep: "ЗАКРЫТЬ АДРЕСА",
        reply: [
            "СТРАХОВЩИК ПРОСИТ ЕЩЁ И ФОТО. НА БЛАНКЕ 312 СПАСЁННЫХ И ШЕСТЬ ПОГИБШИХ.",
            "СКРЫТЫ 312 АДРЕСОВ. ОСТАЛИСЬ ШЕСТЬ ДЕЖУРНЫХ БЕЗ ОТМЕТКИ О ВЫХОДЕ.",
        ],
    },
    Order {
        name: "СОРОК ГРАММОВ",
        site: Cargo,
        guards: 2,
        task: Trace(2, 3),
        brief: "МАГНИТ РОЛИКА УРОНИЛ В ТАРУ БИРКУ СОБАКИ ОЛЕГА. ПО НОМЕРУ МОЖНО ПОДКЛЮЧИТЬ ВЕСЫ.",
        signal: ["НА БИРКЕ НОМЕР.", "ОЛЕГ: ЭТО МОЙ ПЁС."],
        finding: "БИРКА ЗАМЫКАЕТ ЦЕПЬ ВЕСОВ. С НЕЙ ОЛЕГ СМОЖЕТ ГОВОРИТЬ ПО ВТОРОЙ ЛИНИИ. У СКУПЩИКА ОНА ПОЙДЁТ ПОД ПРЕСС.",
        price: 280,
        keep: "ОТКРЫТЬ ЛИНИЮ ОЛЕГА",
        reply: [
            "БИРКА УШЛА В ЛОМ. ПОД ВТОРЫМ СИДЕНЬЕМ ПТ-6 НАЙДЕН ЖИЛЕТ ТОГО САМОГО РЕБЁНКА.",
            "ОЛЕГ: ПОДНИМИ СИДЕНЬЕ. ВИДИШЬ ЛЯМКУ? ЭТО ВАШ БУКСИР ЗАБРАЛ МАЛЕНЬКОГО.",
        ],
    },
    Order {
        name: "ОБРАТНАЯ ТАРА",
        site: Ferry,
        guards: 0,
        task: Lift(1),
        brief: "У РЫНКА ШПУЛЯ НАЙДЕНА ПУСТАЯ КАПСУЛА. ДОСТАНЬ ПЛОМБУ. НА ДНИЩЕ СТАРЫЙ ПОЗЫВНОЙ ПОЛСТАВКИ.",
        signal: ["НА ДНИЩЕ ШТАМП.", "ПТ-6 / 17.07.2175."],
        finding: "САВВА УЗНАЛ ПЛОМБУ. ПРЕЖНИЙ КАПИТАН БУКСИРА ХОЧЕТ ВЗЯТЬ ЕЁ В РУКИ ХОТЯ БЫ ЕЩЁ РАЗ.",
        price: 190,
        keep: "СОХРАНИТЬ ПЛОМБУ",
        reply: [
            "ЛАТУНЬ ПРИНЯТА. СТАРИК У ПРИЛАВКА СПРАШИВАЕТ, КТО ТЕПЕРЬ ВОДИТ ЕГО ПТ-6.",
            "САВВА: ЭТО МОЯ ПЕЧАТЬ. Я ВЫВЕЗ 312. А ТЫ ЗА КЕМ ВЕРНУЛСЯ?",
        ],
    },
    Order {
        name: "ТРЕТЬЯ НОТА",
        site: Repair,
        guards: 1,
        task: Trace(4, 2),
        brief: "ЗАПУСТИ СТЕНД И СНИМИ ПОДШИПНИК. КАПИТАН САВВА УЗНАЕТ НАШУ ЛЕБЁДКУ С ЗАКРЫТЫМИ ГЛАЗАМИ.",
        signal: ["ЛЕБЁДКА ПОЁТ.", "САВВА ПОДХВАТИЛ."],
        finding: "ЗА СТАРЫЙ ПОДШИПНИК ДАЮТ НОВЫЙ С ДОПЛАТОЙ. САВВА ПРОСИТ ОСТАВИТЬ ЕМУ ТРИ НОТЫ НА ЛЕНТЕ.",
        price: 175,
        keep: "ЗАПИСАТЬ ЗВУК",
        reply: [
            "НОВАЯ ЛЕБЁДКА НЕ ПОЁТ. САВВА УЗНАЛ СУДНО ПО СРЕЗУ ЛЕВОГО БОРТА.",
            "НА ТРЕТЬЕЙ НОТЕ САВВА ОБЕРНУЛСЯ. МЫ ПОДАЛИ ЗАЯВКУ НА ШЕСТЬ СМЕНЩИКОВ, ГОВОРИТ.",
        ],
    },
    Order {
        name: "ДЛЯ МИТИ",
        site: Noon,
        guards: 0,
        task: Trace(1, 3),
        brief: "ВОССТАНОВИ У КАССЫ АДРЕС МИТИ. В ТАРЕ КАССЕТА С ГОЛОСОМ МАТЕРИ. МИТЯ ПРОСИТ НЕ ВКЛЮЧАТЬ.",
        signal: ["МИТЯ: ВЫКЛЮЧИ.", "Я ЕЁ УЖЕ УЗНАЛ."],
        finding: "НА КАССЕТЕ МАТЬ ЗОВЁТ МИТЮ ЕСТЬ. РЕПОРТЁР ПРЕДЛАГАЕТ КУПИТЬ ПРАВО НА ПЕРВЫЙ РАЗГОВОР ЗА 11 ЛЕТ.",
        price: 220,
        keep: "ОТДАТЬ МИТЕ ЛИЧНО",
        reply: [
            "РЕПОРТЁР КУПИЛ КАССЕТУ. МИТЯ ПЕРЕСТАЛ БРАТЬ ТРУБКУ.",
            "МИТЯ: ОТ ПЛИТКИ БЫЛО 126. НО ВЫ ЕЙ СКАЖИТЕ, Я УЖЕ ДАВНО ВЫРОС.",
        ],
    },
    Order {
        name: "ПОД КОПИРКУ",
        site: Cargo,
        guards: 2,
        task: Pair(0, 4),
        brief: "СОБЕРИ ПРИНТЕР ИЗ КАТУШКИ И РЕЛЕ. НА ОБОРОТЕ АКТА ПРОСТУПАЮТ ШЕСТЬ ПОДПИСЕЙ. ОДНА ПРИНАДЛЕЖИТ ФАЕ.",
        signal: ["НА КОПИРКЕ СЛОВО.", "ВРЕМЕННО."],
        finding: "НА БУМАГЕ ШЕСТЬ ПОДПИСЕЙ. В ЦИФРОВОЙ КОПИИ ШЕСТЬ ИНВЕНТАРНЫХ НОМЕРОВ. ФАЯ МОЖЕТ ПОДТВЕРДИТЬ ПОДЛОГ НА ТРЕТЬЕЙ ЛИНИИ.",
        price: 340,
        keep: "ОТКРЫТЬ ЛИНИЮ ФАИ",
        reply: [
            "КОПИЯ СДАНА. ПРОЧИТАНО: ДЕЖУРИТЬ ДО ПРИХОДА СМЕНЫ. СРОК ПРОДЛЁН 132 РАЗА.",
            "ФАЯ: МЫ СОГЛАСИЛИСЬ ДО ПРИХОДА СМЕНЫ. НАМ СКАЗАЛИ, ВРЕМЕННО.",
        ],
    },
    Order {
        name: "ЗАКРЫТЫЙ КОНТУР",
        site: Tanker,
        guards: 2,
        task: Trace(2, 4),
        brief: "НА ИНЕЕ РАССОЛ ПОДХОДИТ К ЖИЛОЙ ПАЛУБЕ. ПРОВЕРЬ НАСОС И ЗАБЕРИ РЕЛЕ СЛИВА. БЫСТРЫЙ СБРОС ЗАТОПИТ КАЮТЫ.",
        signal: ["РАССОЛ В СТОКЕ.", "ВНИЗУ ЧЬИ-ТО ВЕЩИ."],
        finding: "ПРИ БЫСТРОМ СЛИВЕ ФИЛЬТР МОЖНО ПРОДАТЬ. ОТКАЧКА В БАК ЕГО ИСПОРТИТ, ЗАТО НЕ ЗАЛЬЁТ СОСЕДЕЙ.",
        price: 300,
        keep: "ОТКАЧАТЬ В БАК",
        reply: [
            "ФИЛЬТР ПРИНЯЛИ СУХИМ. СТРОПАЛЬЩИКИ СПЯТ В КОРИДОРЕ.",
            "КАЮТЫ СУХИЕ. НА ДВЕРИ ПТ-6 МЕЛОМ НАПИСАНО: СОСЕДИ ТЕБЕ ДОЛЖНЫ.",
        ],
    },
    Order {
        name: "ТИХИЙ ЧАС",
        site: Repair,
        guards: 1,
        task: Trace(0, 2),
        brief: "СНИМИ ПИТАНИЕ РАДИО. В ТИШИНЕ СЛЫШНО, КАК СТУЧИТ КОМПРЕССОР У БОЛЬНИЧНОЙ КОЙКИ. ДОСТАНЬ БЛОК.",
        signal: ["СЧЁТЧИК ВДОХОВ.", "КТО-ТО КРУТИТ ВАЛ."],
        finding: "РОДСТВЕННИКИ СМЕНЯЮТ ДРУГ ДРУГА У РУЧНОГО ПРИВОДА. ЭТОТ БЛОК ВЕРНЁТ ПАЛАТЕ АВТОМАТИЧЕСКУЮ ПОДАЧУ ВОЗДУХА.",
        price: 240,
        keep: "ОТДАТЬ В ПАЛАТУ",
        reply: [
            "БЛОК УШЁЛ НА СКЛАД. ДЕЖУРНАЯ КРУТИТ НАСОС ВРУЧНУЮ. ВТОРОЙ ЧАС.",
            "В ПАЛАТЕ ВПЕРВЫЕ ТИХО. АЛЛА ШЕПОТОМ ПРОСИТ ЕЩЁ МИНУТУ НЕ ВКЛЮЧАТЬ МУЗЫКУ.",
        ],
    },
    Order {
        name: "ОДНО ТЕЛО",
        site: Tanker,
        guards: 2,
        task: Pair(3, 4),
        brief: "ОДИН РЕЗЕРВУАР ТЁПЛЫЙ. ЗАБЕРИ ПРОБУ И РЕЛЕ. КОМПАНИЯ ПЛАТИТ ЗА ОБХОД ОЧЕРЕДИ. АЛЛА ПРОСИТ ОТКАЗАТЬ.",
        signal: ["ГОТОВО ОДНО ТЕЛО.", "АЛЛА: ТАМ МОЙ МУЖ."],
        finding: "ПОКУПАТЕЛЬ ПРОСИТ ПЕРЕСТАВИТЬ СВОЙ НОМЕР ПЕРЕД НОМЕРОМ МУЖА АЛЛЫ. ОНА ВОСЕМЬ ЛЕТ ЖДАЛА ЭТОГО ЗВОНКА.",
        price: 420,
        keep: "СОХРАНИТЬ ОЧЕРЕДЬ",
        reply: [
            "КОРПОРАТИВНЫЙ КУРЬЕР УШЁЛ НА СВОИХ НОГАХ. АЛЛА: ТАМ СЛЕДУЮЩИЙ МОЙ МУЖ. ВОСЕМЬ ЛЕТ ЖДЁТ.",
            "АЛЛА: МУЖ СЕГОДНЯ САМ ПОДПИСАЛ БУМАГУ. ЗА ВОСЕМЬ ЛЕТ ЗАБЫЛ, КАКУЮ РУКУ ПОДАВАТЬ.",
        ],
    },
    Order {
        name: "МЕСТО ПУСТУЕТ",
        site: Repair,
        guards: 2,
        task: Trace(1, 4),
        brief: "В ЗАКРЫТОЙ ЯЧЕЙКЕ ИСЫ ЛЕЖИТ ПОДЛИННИК НАРЯДА. ДЛЯ ЛИЧНОГО ВЫКУПА НУЖНО СОХРАНИТЬ ЕГО И СВЯЗЬ С ИСОЙ.",
        signal: ["ИСА: НАШЁЛ НАРЯД?", "СМОТРИ НА ОБОРОТ."],
        finding: "ПРОДАЖА ПОДЛИННИКА ЛИШИТ ТЕБЯ СВИДЕТЕЛЯ И ПРАВА НА ЛИЧНЫЙ ВЫКУП. ЧЕТВЁРТАЯ ЛИНИЯ ПОЗВОЛИТ ИСЕ ДАТЬ ПОКАЗАНИЯ.",
        price: 390,
        keep: "ОТКРЫТЬ ЛИНИЮ ИСЫ",
        reply: [
            "ПОДЛИННИК ОПЕЧАТАН. ЛИЧНЫЙ ВЫКУП ЗАКРЫТ. ВМЕСТО ЛЮДЕЙ ДОЛЖНЫ БЫЛИ ПОСТАВИТЬ АВТОМАТЫ.",
            "ИСА: АВТОМАТЫ ПРОДАЛИ ДВАЖДЫ. У МЕНЯ ОБА ЧЕКА. ЕСЛИ ХОЧЕШЬ ВЫКУПИТЬ СЕБЯ, НЕ ШЛИ ИХ В ПОРТ.",
        ],
    },
    Order {
        name: "МЕЖДУ РЕКЛАМОЙ",
        site: Ferry,
        guards: 0,
        task: Trace(0, 4),
        brief: "У ГРЕБНЯ РАДИО ЛОВИТ СТУК В ПАУЗАХ РЕКЛАМЫ. ПРОВЕРЬ КАБЕЛЬ И ВЫНЕСИ ПРИЁМНИК. СЛЫШНЫ ТРИ БРОСКА.",
        signal: ["ТИХАЯ ВОДА / 2182.", "ФАКТА СМЕРТИ НЕТ."],
        finding: "ТРОЕ ПРОПАЛИ В ЧЕРВОТОЧИНЕ ЧЕТЫРЕ ГОДА НАЗАД. ИЗ ПРИЁМНИКА ДОНОСИТСЯ СПОР, КОМУ СПАТЬ У ОКНА НАД ТАВЕРНОЙ.",
        price: 210,
        keep: "ОСТАВИТЬ ЧАСТОТУ",
        reply: [
            "РЕКЛАМА ВЫКУПИЛА ПАУЗУ. НИНА ПЕРЕШЛА НА ЧАСТОТУ БУКСИРА.",
            "ТИХАЯ ВОДА, ПРОПАЛА В 2182. ТРИ МАЯКА ЖИВЫ. СКВОЗЬ ШУМ: С ТРЕТЬЕГО ПОПАДУ. И ЗВОН КРУЖЕК.",
        ],
    },
    Order {
        name: "ВТОРАЯ ТАРЕЛКА",
        site: Repair,
        guards: 2,
        task: Pair(0, 4),
        brief: "СОБЕРИ ДЛЯ НИНЫ ЗАПАСНОЙ ПЕРЕДАТЧИК. НУЖНЫ КАТУШКА И СИЛОВОЕ РЕЛЕ. НА ПРИЁМКЕ ДОРОГО БЕРУТ МЕДЬ.",
        signal: ["РЕЗЕРВ НА СВЯЗИ.", "СЛЫШУ СОСЕДЕЙ."],
        finding: "ЕСЛИ ПОДАТЬ ПИТАНИЕ, СОСЕДИ ПРОВЕДУТ ПОСЛЕДНИЙ КАТЕР БЕЗ ОХРАНЫ. ЕСЛИ СНЯТЬ МЕДЬ, НА ПАРОМЕ ОСТАНЕТСЯ ИНСПЕКТОР.",
        price: 310,
        keep: "ПИТАТЬ АНТЕННУ",
        reply: [
            "МЕДЬ СДАНА. ОСТАЛСЯ ОДИН ДАЛЬНИЙ ВЫЗОВ.",
            "ТАРЕЛКА ПОЙМАЛА СОСЕДНИЙ КАТЕР. СТРОПАЛЬЩИКИ УЖЕ ПОЛУЧИЛИ НАШИ КООРДИНАТЫ.",
        ],
    },
    Order {
        name: "ПЛОХИЕ НОВОСТИ",
        site: Cargo,
        guards: 2,
        task: Lift(4),
        brief: "СНИМИ БЛОК ПЕРЕДАЧИ. ПУБЛИКАЦИЯ В ПОРТУ ЗАКРОЕТ ЛИЧНЫЙ ВЫКУП. ПРИ ПРОДАЖЕ БЛОКА ДОКУМЕНТЫ ОСТАНУТСЯ У ТЕБЯ.",
        signal: ["ПОРТ ЖДЁТ АКТ.", "ЭФИР ОТКРЫТ."],
        finding: "ПУБЛИКАЦИЯ ЗАКРОЕТ ВОЗМОЖНОСТЬ ВЫКУПИТЬ СЕБЯ. ЕСЛИ СДАТЬ ПЕРЕДАТЧИК, АКТ ОСТАНЕТСЯ В СЕЙФЕ ПТ-6.",
        price: 360,
        keep: "ОБНАРОДОВАТЬ АКТ",
        reply: [
            "ДАЛЬНЯЯ ПЕРЕДАЧА ОТМЕНЕНА. В ПОРТУ ПО-ПРЕЖНЕМУ ЖДУТ АКТ ОБ ОТСУТСТВИИ ЛЮДЕЙ.",
            "ПОРТ ПРИНЯЛ ВЕДОМОСТЬ. ДЕЛО ОТКРЫТО. ЛИЧНУЮ СДЕЛКУ СНЯЛИ С ПОВЕСТКИ.",
        ],
    },
    Order {
        name: "СВОЙ ГОЛОС",
        site: Tanker,
        guards: 2,
        task: Trace(4, 1),
        brief: "НИНА УЗНАЛА ТВОЙ НАРЯД. ОТКЛЮЧИ ПОВТОР И ДОСТАНЬ ИЗ ЗАМКА КЛЮЧ СВЯЗИ. СВЕРЬ ДАТУ ОТПРАВКИ.",
        signal: ["НИНА: ТЫ СМЕНЩИК.", "СВЕРЬ ДАТУ ЗАЯВКИ."],
        finding: "АЛЛА НАШЛА БУКСИР ДО ОБЪЯВЛЕНИЯ КОНКУРСА. НИНА ПРОСИТ ОТДАТЬ ЕЙ ПЯТОЕ ГНЕЗДО. ЗА ВСЕ ЭТИ ГОДЫ ОНА ГОВОРИЛА ТОЛЬКО РЕКЛАМОЙ.",
        price: 340,
        keep: "ОТКРЫТЬ ЛИНИЮ НИНЫ",
        reply: [
            "ЗАПИСЬ ПРОДАНА. НАРЯД ОТПРАВЛЕН ЗА СУТКИ ДО КОНКУРСА. АЛЛА ИСКАЛА ИМЕННО ПТ-6.",
            "НИНА: ТОЛЬКО СУДНО ЭВАКУАЦИИ МОЖЕТ ПРИНЯТЬ СМЕНУ. АЛЛА САМА НАШЛА ТЕБЕ ЭТОТ БУКСИР.",
        ],
    },
    Order {
        name: "ПОСЛЕДНИЙ КАТЕР",
        site: Ferry,
        guards: 1,
        task: Trace(2, 1),
        brief: "ПЛАВИЛЬЩИК АВГУСТ У ВОРОТ. НА ТРОСЕ КАТЕР И КОНТЕЙНЕР. СВЕРЬ НАТЯЖЕНИЕ И ДОСТАНЬ ФИКСАТОР.",
        signal: ["ЯКОВ: НЕ ВИЖУ КОРМУ.", "ПОДЕРЖИ ЕЩЁ."],
        finding: "ПОКУПАТЕЛЬ ЗАРЕЗЕРВИРОВАЛ ОКНО ДЛЯ КОНТЕЙНЕРА. ЕСЛИ ПРОПУСТИТЬ КАТЕР ПЕРВЫМ, ПРЕМИЮ СНИМУТ.",
        price: 410,
        keep: "ПРОПУСТИТЬ КАТЕР",
        reply: [
            "ПЕРВЫМ УШЁЛ КОНТЕЙНЕР. ЯКОВ ПРОСИТ ПОДОЖДАТЬ. ОН ВСЁ ЕЩЁ ДЕРЖИТ КАТЕР.",
            "КАТЕР ВЫШЕЛ. ОБРАТНО ПО ТРОСУ ИДУТ ПУСТЫЕ ЖИЛЕТЫ.",
        ],
    },
    Order {
        name: "ДВЕ ПОЛОВИНЫ",
        site: Tanker,
        guards: 4,
        task: Pair(1, 2),
        brief: "СЕКЦИИ СТАНЦИИ СХОДЯТСЯ ПОД РЕЗАК. СНЯТЬ СТОПОР И МОТОР. ИХ МОЖНО ОСТАВИТЬ ДЛЯ ТОРМОЗА.",
        signal: ["ТОРМОЗ РАЗОМКНУТ.", "НА ТРОСЕ ВСЯ СТАНЦИЯ."],
        finding: "ЕСЛИ ОТДАТЬ ДЕТАЛИ ЯКОВУ, ОН УДЕРЖИТ ВОРОТА БЕЗ ПОМОЩИ ОХРАНЫ. ЗА ТОТ ЖЕ СПЛАВ ПЛАТЯТ ПО ДВОЙНОМУ ТАРИФУ.",
        price: 380,
        keep: "СОБРАТЬ ТОРМОЗ",
        reply: [
            "СПЛАВ ОПЛАЧЕН. ЯКОВ ДЕРЖИТ РУЧНУЮ ЛЕБЁДКУ. СЛЫШНО, КАК ОН СЧИТАЕТ ОБОРОТЫ.",
            "ТОРМОЗ ВСТАЛ НА МЕСТО. ЯКОВ ПЕРЕСТАЛ СЧИТАТЬ. СПРАШИВАЕТ, КУДА ДЕЛИ ЕГО ОБЕД.",
        ],
    },
    Order {
        name: "ПОКА ДЕРЖУ",
        site: Repair,
        guards: 2,
        task: Trace(2, 4),
        brief: "ОТ ПРИВОДА ПРОЙДИ К РЕЛЕ ВОРОТ. ЯКОВ ДАЁТ ДОБРО НА ПОДМЕНУ. ЭТО ПОСЛЕДНЕЕ ГНЕЗДО ПТ-6.",
        signal: ["ЯКОВ: КАТЕР ВЫШЕЛ.", "МОЖНО Я ТЕПЕРЬ ПОЕМ?"],
        finding: "ШЕСТОЙ КАНАЛ ЗАНИМАЕТ ПОСЛЕДНЕЕ ГНЕЗДО ПТ-6. ЕСЛИ ПРОДАТЬ РЕЛЕ, ЯКОВ ОСТАНЕТСЯ НА ВОРОТАХ.",
        price: 450,
        keep: "ОТКРЫТЬ ЛИНИЮ ЯКОВА",
        reply: [
            "С ПОСТА СНЯТ ЗАВОДСКОЙ НОМЕР. В ОПИСИ ГРУЗА ЗНАЧИТСЯ ОДНА ХОЛОДНАЯ ПОРЦИЯ.",
            "ЯКОВ: ВИЖУ КОРМУ. ЗАБИРАЙ. СКАЖИ РАЕ, Я УЖЕ ИДУ.",
        ],
    },
    Order {
        name: "ДО ПРИХОДА СМЕНЫ",
        site: Noon,
        guards: 4,
        task: Trace(1, 3),
        brief: "ВОЗВРАЩАЙСЯ К ДВЕРИ СТОЛОВОЙ. ЗА ПОСЛЕДНЕЙ БАНКОЙ ЛЕЖИТ ПЕЧАТЬ ПТ-6. ПОДПИСЬ ПОСТАВИШЬ ДОМА.",
        signal: ["ДОЛЖНОСТЬ: СМЕНЩИК.", "КОЛИЧЕСТВО: ОДИН."],
        finding: "ПЕЧАТЬ НА БОРТУ.",
        price: 0,
        keep: "",
        reply: [
            "",
            "",
        ],
    },

];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Weight,
    Relief,
    Port,
    Freedom,
}
impl Ending {
    pub const ALL: [Self; 4] = [Self::Weight, Self::Relief, Self::Port, Self::Freedom];
    pub fn title(self) -> &'static str {
        match self {
            Self::Weight => "ПРИНЯТО ПО ВЕСУ",
            Self::Relief => "ОСТАЮСЬ ЗА СТАРШЕГО",
            Self::Port => "ШЕСТЬ МЕСТ ДО ПОРТА",
            Self::Freedom => "СВОБОДНЫЙ БОРТ",
        }
    }
    pub fn epilogue(self) -> &'static str {
        match self {
            Self::Weight=>"ДОЛГ СПИСАН. ПОСТЫ УШЛИ НА СКЛАД С ГРУЗОМ. В НОВОЙ КАЮТЕ ДВЕРЬ МЕДЛИТ, БУДТО ПРОПУСКАЕТ КОГО-ТО ЗА ТОБОЙ.",
            Self::Relief=>"ТЫ ПРИНЯЛ ВАХТУ. АВГУСТ ОСТАНОВИЛ РЕЗАК. НОВЫЙ УТИЛИЗАТОР СТУЧИТ В ДВЕРЬ. НА ЭТОТ РАЗ ЕМУ ОТКРЫВАЕШЬ ТЫ.",
            Self::Port=>"ШЕСТЬ ГОЛОСОВ ПОДТВЕРДИЛИ ВЫХОД. В ПОРТУ ЗАКАЗАЛИ СЕМЬ ЗАВТРАКОВ. ПЕРВЫЙ РАЗ ЗА ТЕБЯ ЗАПЛАТИЛИ ЛЮДИ.",
            Self::Freedom=>"ТЕБЕ ВЕРНУЛИ ПРАВО НА СМЕРТЬ. ДЕЛО ОСТАЛЬНЫХ ОПЕЧАТАНО. В ДОГОВОРЕ ВМЕСТО НОМЕРА ПУСТАЯ СТРОКА ДЛЯ ИМЕНИ.",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Sell,
    Keep,
    Sign(Ending),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Logbook {
    // One bit per completed order. Bit 0 belongs to the canteen lock.
    kept: u32,
    done: usize,
    pub(crate) pending: bool,
    ending: Option<Ending>,
    pub(crate) sold: [u8; 7],
    wrecks: [u32; 6],
}
impl Logbook {
    pub fn done(&self) -> usize {
        self.done
    }
    pub fn pending(&self) -> bool {
        self.pending
    }
    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }
    pub fn kept(&self, number: usize) -> bool {
        (1..=self.done).contains(&number) && self.kept & (1 << (number - 1)) != 0
    }
    pub fn links(&self) -> usize {
        POSTS.iter().filter(|(n, _)| self.kept(*n)).count()
    }
    pub fn allows(&self, e: Ending) -> bool {
        match e {
            Ending::Weight => true,
            Ending::Relief => self.links() > 0,
            Ending::Port => self.links() == POSTS.len(),
            Ending::Freedom => self.kept(16) && !self.kept(19),
        }
    }
    pub fn vault_powered(&self) -> bool {
        self.sold[Flight::Vault as usize] & 1 == 0
    }
    pub fn serial(&self, flight: Flight) -> u32 {
        match flight {
            Flight::Story => self.done as u32 + 1,
            Flight::Ferry => self.wrecks[0].saturating_add(1),
            Flight::Tanker => self.wrecks[1].saturating_add(1),
            Flight::Relay => self.wrecks[2].saturating_add(1),
            Flight::Vault => self.wrecks[3].saturating_add(1),
            Flight::Mine => self.wrecks[4].saturating_add(1),
            Flight::Pit => self.wrecks[5].saturating_add(1),
        }
    }
    pub fn order(&self, flight: Flight) -> Option<Order> {
        if flight == Flight::Story {
            let mut order = *JOBS.get(self.done)?;
            if self.done == 20 && self.kept(18) {
                order.guards = 0;
                order.brief = "СОСЕДИ УСЛЫШАЛИ ВТОРУЮ ТАРЕЛКУ И УВЕЛИ ИНСПЕКТОРА. ПРОВЕРЬ ТРОС И ДОСТАНЬ ФИКСАТОР. КАТЕР ЖДЁТ.";
            }
            if self.done == 22 && self.kept(22) {
                order.guards = 0;
                order.brief = "ТОРМОЗ ДЕРЖИТ. ЯКОВ ОТОЗВАЛ ОХРАНУ. ПРОВЕРЬ ПРИВОД И ВЫНЕСИ РЕЛЕ ШЕСТОЙ ЛИНИИ.";
            }
            if self.done == 21 && self.kept(6) {
                order.guards -= 2;
                order.brief = "МОТОР С МЕРЫ ВЗЯЛ НАГРУЗКУ. ДВЕ ЧУЖИЕ БРИГАДЫ НЕ НУЖНЫ. ЗАБЕРИ СТОПОР И ПРИВОД ДЛЯ ТОРМОЗА.";
            }
            if self.done == 1 && !self.kept(1) {
                order.brief = "ЗАМОК ПРОДАН. В ПАМЯТИ КАССЫ ПРОСЬБА РАИ. ПРОВЕРЬ ЗАРУБКУ 123 СМ И СНИМИ ПЛИТКУ ПОД БАНКОЙ.";
            }
            return Some(order);
        }
        let n = self.serial(flight) as usize;
        if flight == Flight::Mine || flight == Flight::Pit {
            let pit = flight == Flight::Pit;
            let (a, b) = if n % 2 == 1 { (1, 2) } else { (2, 1) };
            return Some(Order {
                site: if pit { Pit } else { Mine },
                name: if pit { "РАЗЛОМ" } else { "ЖИЛА-12" },
                guards: if pit { 8 } else { 6 },
                task: if pit { Seals(a, b, 4) } else { Trace(a, 4) },
                brief: if pit {
                    "ИНА: ПРОВЕРЬ ОБА ЗАТВОРА. БУРИ КРАСНУЮ ЖИЛУ ЧЕТЫРЕ СЕКУНДЫ. ЕСЛИ В КЕРНЕ ЕСТЬ ЗУБЫ, СДАЙ ЕГО КАК РУДУ."
                } else {
                    "ИНА: НАСТРОЙ БУР НА ПУЛЬТЕ. У СИНИХ КРИСТАЛЛОВ НАЖМИ BORE. ДВЕ С ПОЛОВИНОЙ СЕКУНДЫ БУДЕТ ШУМНО. ОТОЙДЁШЬ ИЛИ ВЫСТРЕЛИШЬ, ПРИДЁТСЯ НАЧАТЬ ЗАНОВО."
                },
                signal: if pit {
                    ["В КЕРНЕ ТВОЯ ПЛОМБА.", "СМЕНА ЕЩЁ ИДЁТ."]
                } else {
                    ["КОБАЛЬТ В ТРЮМ.", "СТУК ПРОДОЛЖАЕТСЯ."]
                },
                price: if pit { 760 } else { 480 },
                finding: "",
                keep: "",
                reply: ["", ""],
            });
        }
        if flight == Flight::Vault {
            return Some(Order {
                name: "СЛЕПОК-17",
                site: Vault,
                guards: 8,
                task: if n % 2 == 1 { Seals(1, 2, 4) } else { Seals(2, 1, 4) },
                brief: "НИКА: ЗДЕСЬ ВОСЕМЬ ТВОИХ СВИДЕТЕЛЬСТВ О СМЕРТИ. СЧИТАЙ ПЕЧАТИ И ВЫНЕСИ РЕЛЕ. СНЯТИЕ COIL ГАСИТ СИРЕНЫ И МАРШРУТ. ЗА ЦЕЛУЮ СЕТЬ ДОПЛАТЯТ.",
                signal: ["ДЕВЯТАЯ ЗАПИСЬ.", "ВРЕМЯ СМЕРТИ ЗАВТРА."],
                finding: "",
                price: VAULT_PREMIUM,
                keep: "",
                reply: ["", ""],
            });
        }
        if flight == Flight::Relay {
            let (node, brief) = if n % 2 == 1 {
                (1,"ВОЛК, СКАНИРУЙ ЗАМОК НА ЗАПАДЕ. СИРЕНУ УСЛЫШИТ ОХРАНА. ЗАБЕРИ РЕЛЕ ЗА КОЛЬЦОМ И УХОДИ ЧЕРЕЗ ШЛЮЗ.")
            } else {
                (2,"ВТОРАЯ ЛИНИЯ ПОЁТ. СЧИТАЙ МОТОР НА ВОСТОКЕ И УХОДИ ОТ СИРЕНЫ. СНИМИ РЕЛЕ В ДАЛЬНЕМ ОТСЕКЕ.")
            };
            return Some(Order {
                name: "КОЛЬЦО-9",
                site: Relay,
                guards: 6,
                task: Trace(node, 4),
                brief,
                signal: ["ГОЛОС ИЗ РЕЛЕ", "ПРОСИТ НЕ ВКЛЮЧАТЬ."],
                finding: "",
                price: 360,
                keep: "",
                reply: ["", ""],
            });
        }
        let (site, guards, name, brief, price, items) = if flight == Flight::Ferry {
            (Ferry,0,["ЛАСТОЧКА","СЕВЕР","БЕЛАЯ НОЧЬ","ПРИБОЙ"],
             "БРОШЕННЫЙ ПАРОМ. КРЕСЛА ВЫВЕЗЛИ, БАГАЖ ОСТАЛСЯ. ДОСТАВЬ УЗЕЛ В РАМКЕ. КООПЕРАТИВ ДОПЛАТИТ К ЦЕНЕ ЛОМА.",70,[2,1,3,4,0])
        } else {
            (Tanker,4,["КИТ","ХОЛОДНЫЙ ЛУЧ","КИЛЬ","СЕДЬМОЙ ЛЁД"],
             "ЛЕДОВЫЙ ТАНКЕР. ЧУЖАЯ БРИГАДА УЖЕ НА ПАЛУБЕ. ЗАБЕРИ ДЕТАЛЬ В РАМКЕ. ПРЕМИЮ ПЛАТЯТ СВЕРХ ЦЕНЫ ЛОМА.",190,[4,2,1,0,3])
        };
        Some(Order {
            name: name[(n - 1) % 4],
            site,
            guards,
            task: Lift(items[(n - 1) % 5]),
            brief,
            signal: ["УЗЕЛ ЗАКРЕПЛЁН.", "ПРЕМИЯ ПРИ СТЫКОВКЕ."],
            finding: "",
            price,
            keep: "",
            reply: ["", ""],
        })
    }

    pub(crate) fn finish(&mut self, flight: Flight, bag: u8, success: bool) {
        let slot = flight as usize;
        self.sold[slot] |= bag;
        if success {
            if flight == Flight::Story {
                self.pending = true;
            } else {
                self.wrecks[slot - 1] = self.wrecks[slot - 1].saturating_add(1);
                self.sold[slot] = 0;
            }
        }
    }
    pub(crate) fn decide(&mut self, choice: Decision) -> Option<i64> {
        if !self.pending {
            return None;
        }
        let job = JOBS.get(self.done)?;
        let mut premium = 0;
        match (self.done + 1 == JOBS.len(), choice) {
            (true, Decision::Sign(e)) if self.allows(e) => self.ending = Some(e),
            (false, Decision::Keep) => self.kept |= 1 << self.done,
            (false, Decision::Sell) => premium = job.price,
            _ => return None,
        }
        self.sold[0] = 0;
        self.pending = false;
        self.done += 1;
        Some(premium)
    }
    pub(crate) fn free_save(&self, flight: Flight) -> (u8, u32) {
        let slot = flight as usize;
        (self.sold[slot], self.wrecks[slot - 1])
    }
    pub(crate) fn restore_free(&mut self, flight: Flight, sold: u8, completed: u32) -> Option<()> {
        let slot = flight as usize;
        self.wrecks[slot - 1] = completed;
        let task = self.order(flight)?.task;
        if sold >= 32 || sold & task.mask() != 0 {
            return None;
        }
        self.sold[slot] = sold;
        Some(())
    }
    pub(crate) fn encode(&self) -> String {
        format!(
            "{} {} {} {} {} {} {} {} {}",
            self.done,
            self.kept,
            u8::from(self.pending),
            self.ending.map_or(0, |e| e as u8 + 1),
            self.sold[0],
            self.sold[1],
            self.sold[2],
            self.wrecks[0],
            self.wrecks[1]
        )
    }
    pub(crate) fn decode<'a>(f: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        let done = f.next()?.parse::<usize>().ok()?;
        let kept = f.next()?.parse::<u32>().ok()?;
        let pending = match f.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        let ending = match f.next()?.parse::<usize>().ok()? {
            0 => None,
            n => Some(*Ending::ALL.get(n - 1)?),
        };
        let sold = [
            f.next()?.parse().ok()?,
            f.next()?.parse().ok()?,
            f.next()?.parse().ok()?,
            0,
            0,
            0,
            0,
        ];
        let wrecks = [f.next()?.parse().ok()?, f.next()?.parse().ok()?, 0, 0, 0, 0];
        let book = Self {
            done,
            kept,
            pending,
            ending,
            sold,
            wrecks,
        };
        if done > JOBS.len()
            || kept >> done.min(JOBS.len() - 1) != 0
            || (done == JOBS.len()) != ending.is_some()
            || ending.is_some_and(|e| pending || !book.allows(e))
        {
            return None;
        }
        for flight in [Flight::Story, Flight::Ferry, Flight::Tanker] {
            let mask = sold[flight as usize];
            if mask >= 32
                || book
                    .order(flight)
                    .is_some_and(|o| mask & o.task.mask() != 0)
            {
                return None;
            }
        }
        Some(book)
    }
}
