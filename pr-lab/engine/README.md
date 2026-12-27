# Rapier · предсказание контакта

В [PR #114](https://github.com/dimforge/rapier/pull/114) [замечание](https://github.com/dimforge/rapier/pull/114#discussion_r578411687) указало на пропущенный член предсказания для отскакивающего контакта. [Следующий исправляющий коммит](https://github.com/dimforge/rapier/commit/5e7eedc3fdf74b49ecd999b003570bf352ee3f11) включает его в обоих случаях. PR принят 18 февраля 2021 года.

* [Проверенная версия](https://github.com/dimforge/rapier/blob/f79dcf981e69c70910708839e448d86b003d1d11/src/dynamics/solver/velocity_constraint.rs#L242-L246)
* [Исправленная версия](https://github.com/dimforge/rapier/blob/5e7eedc3fdf74b49ecd999b003570bf352ee3f11/src/dynamics/solver/velocity_constraint.rs#L242-L245)
* [Определение is_bouncy](https://github.com/dimforge/rapier/blob/5e7eedc3fdf74b49ecd999b003570bf352ee3f11/src/geometry/contact_pair.rs#L130-L145)
* База PR `9a15838ad568958273218b678ac22e53bb0a0842`

В [review.rs](review.rs) и [fixed.rs](fixed.rs) находятся исходные выражения из `VelocityConstraint::generate` и метод `SolverContact::is_bouncy`. Для эксперимента выражения перенесены в `contact_rhs` с параметрами, а контакт и двумерный вектор заменены небольшими структурами. Тип `Real` выбран как `f32`. Метод `Vector::dot` и вычитание реализованы стендом. Проверка вычисляет только правую часть нормального ограничения. Она не запускает решатель контактов, не подтверждает достижимость всех сочетаний в мире и не проверяет SIMD или варианты точности.

Контракт правой части задаёт сумму относительной скорости по нормали с коэффициентом восстановления и `max(dist, 0) * inv_dt`. Второе слагаемое учитывается и при отскоке. Вход `vel1=(-4,0), vel2=(0,0), normal=(1,0), dist=0.125, restitution=0.5, impulse=0, inv_dt=8` даёт `-6` до и `-5` после. На сетке из 120 случаев различаются 30 значений.

```sh
python3 pr-lab/engine/run.py
python3 pr-lab/engine/run.py --fetch
```

При первом запуске скрипт получает исходные файлы через `gh`, проверяет SHA-256 и сравнивает извлечённые выражения с сохранёнными обёртками. Последующие запуски используют кеш в `.tools/pr-lab/engine`. `--fetch` повторно получает исходники для сверки. Для проверки требуется `rustc`. Исходные проекты и их сборочные скрипты не запускаются. `--write-sources` явно перезаписывает обёртки после проверки хешей.

Исходные фрагменты Rapier распространяются по Apache License 2.0, копия лицензии находится в [LICENSE](LICENSE). Каталог можно архивировать вместе с результатами A/B после проверки стенда.
