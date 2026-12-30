# Collector urchin, long-spined urchin and sea cucumber

Code: `reef-core/src/urchin.rs`, `reef-core/src/cucumber.rs`.
How to read the tables: [README](README.md#how-to-read-these-pages).

## Collector urchin, *Tripneustes gratilla*

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Growth | 0.45 mm a day when small, slowing to zero at 160 mm: 5 to 57 mm in 147 days | 5.17 to about 56 mm in 147 days in culture ([Dworjanyn & Byrne 2018][dwor]); 60 mm in 5 to 10 months elsewhere ([Toha et al. 2017][toha]) | this species |
| Largest size | 160 mm | up to 160 mm (Toha et al. 2017) | this species |
| Walking | 1.3 m a day at 60 mm | 1.3 m a day (Nojima & Mukai 1985, quoted by Toha et al.), in seagrass | this species; three times more by night than by day is assumed |
| Food | 0.08 g dry × mass^0.6 a day | 2.3 to 6.1 g a day in small, 9.4 to 12.6 in medium, 12.4 to 15.2 in large animals ([Westbrook et al. 2015][west], fresh algae) | assumed, checked against it |
| Favourite food | Sargassum and a sheet of nori, then turf, diatoms, coralline, cyanobacteria | Sargassum among its favourites of 29 algae ([Seymour et al. 2013][seym]) | first place published, the rest assumed |
| Coralline | scraped bare along its path | Young ones cleared the surfaces of coral plugs ([Barrows et al. 2023][barr]). **But** on Hawaiian reefs at low density coralline cover did not fall ([Neilson et al. 2018][neil]) | one tank study against one reef study |

**Assumed**, usual for urchins: fresh mass 0.00075 × diameter^2.8 (g, mm), tissue composition, respiration, share of food absorbed (65% C, 75% N, 60% P), 30% of its mass as calcite with 12% magnesium, death at 35% of the normal tissue, a trail half as wide as the shell, and reaching half a shell width beyond it.

Not modelled: spawning, covering itself with algae and rubble.

## Long-spined urchin, *Diadema setosum*

What is not listed here works as in the collector urchin, with the same numbers.

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Growth | 0.105 mm a day when small, slowing to zero at 89 mm | 0.47 to 9.52 mm in the first three months of culture ([Aminur Rahman et al. 2015][rahm]) | this species |
| Largest shell | 89 mm | 19 to 89 mm, mean 50, in 160 wild ones ([Vafidis et al. 2021][vafi]); up to 78 mm ([Burhanuddin et al. 2025][burh]) | this species |
| Fresh mass | 0.00165 × diameter^2.73 (g, mm) | mean 72 g at 48 mm; exponent 2.68 to 2.79 at two places, factor 0.0014 and 0.0019 (Burhanuddin et al.) | this species, between the two places |
| Walking | 3.7 m a night at 60 mm, at 33 cm an hour | 3.7 ± 1.2 m a night, 33 ± 26 cm an hour, shells over 55 mm ([Tuya et al. 2004][tuya]) | **relative**, the *Diadema* of the Canaries (*D. antillarum* in the paper, now *D. africanum*) |
| Day | in the darkest hole near by, back there every morning | hides in crevices and under overhangs, above all in strong light (Vafidis et al.); most tagged ones returned to the same crevice (Tuya et al.) | this species; return in the relative |
| Spines | 4.5 times the shell at 9.5 mm, relatively shorter in larger ones | 42.9 mm at a shell of 9.52 mm (Aminur Rahman et al.) | this species; the shortening judged from photos |
| Eats *Xenia* | bites off polyps within 12 mm of its shell | seen by the owner of this project, who cleared a tank of *Xenia* with one | one tank |

In a tank (one of 3 cm in a lean young tank, 30 days): 112 polyps of *Xenia* without it, 52 with it, and it still lost weight (0.69 of its normal tissue). With 0.15 g of nori a day it was back at 0.85 after 12 more days.

**Assumed**: how far it looks for a hole (0.6 m) and how it weighs distance against darkness, the light at which it turns home, twice its night speed on the way; that both urchins keep half their width off stinging tentacles, and that the polyps of large-polyped corals and anemones draw in when an urchin is nearer than one and a half times its width, and are shut at a quarter.

Not modelled: wearing down rock (0.31 g of limestone a day at 30 mm in the Red Sea, [bioerosion study][bioe]), nibbling at stony corals and mushrooms, which some keepers report, venom, and spawning.

## Sea cucumber, *Holothuria atra*

| What | In the model | Published | Basis |
| --- | --- | --- | --- |
| Weight from length | 0.0406 × length³ (g, cm) | derived from [Ebert 1978][eber] | this species |
| Growth, largest length | 0.11 per year, 32.4 cm | 0.106 per year, about 32 cm (same) | this species |
| Sand eaten | 3.0 g × mass^0.65 a day: 21 g at 21 g | about 80 g a day for a larger animal ([Webb et al. 1977][webb]); 52 g ([One Tree Reef study][otr]); 38 to 68 g (Uthicke 1999, not opened) | this species; scaling with size assumed |
| Pellets | 204 a day | 8.5 an hour of 0.4 g (Webb et al.) | this species |
| Aragonite dissolved in the gut | 0.06% of the sand | 0.05 to 0.07% (One Tree Reef study; the page we could open does not show the numbers) | this species |
| Food absorbed | 30% C, 40% N, 36% P | 30% C and 40% N ([Moriarty 1982][mori]); 36% P (Webb et al.). Webb et al. found only 9.5% for carbon | this species. **Sources disagree on carbon**; Moriarty's value is kept because the nitrogen comes from the same study |
| Composition | 27% C, 6.95% N, 0.156% P of dry weight | the same (Webb et al.) | this species |
| Respiration | 0.09 mg O2/h × mass^0.42 | the same at 27 °C ([Kodama et al. 2015][koda]) | relative, *H. scabra* |
| Crawling | 2.5 m a day at 8 cm | *H. atra* 0 to 52 m a day (Yamanouchi 1939, quoted by [Pierrat et al. 2022][pier]); 8 m in *H. arguinensis* ([Purcell et al. 2023][purc]) | assumed within that range |
| Feeding | day and night, on the surface, takes coarse grains | review of wild diets (Pierrat et al. 2022) | this species |

**Assumed**: width of the mouth, share of films and waste picked up in one pass, pellets lasting 2 days, half respiration when starving, death below 20% of its best weight.

Independent check: where *H. scabra* was removed in Fiji, oxygen reached 12 mm into the sand instead of 32 ([Lee et al. 2018][lee]). The water also warmed to 31.2 °C during that study, so not all of this is due to the animals.

Not modelled: splitting in two, poison of a dying animal, climbing, injuries from pumps, eating small sand animals.

## References

- Read in December 2026: [Dworjanyn & Byrne 2018][dwor], Proc. R. Soc. B 285, 20172684; [Toha et al. 2017][toha], Ocean Life 1, 1–10; [Westbrook et al. 2015][west], PeerJ 3, e1235; [Barrows et al. 2023][barr], PeerJ 11, e16113; [Neilson et al. 2018][neil], PeerJ 6, e5332; [Webb, DuPaul & D'Elia 1977][webb], 3rd Int. Coral Reef Symp., 409–415; [Ebert 1978][eber], Pac. Sci. 32, 183–191; [Kodama et al. 2015][koda], JARQ 49, 79–84; [Lee et al. 2018][lee], PeerJ 6, e4773; [Purcell et al. 2023][purc], Coral Reefs 42, 1059–1066; [Pierrat et al. 2022][pier], Biol. Rev. 97, 273–298
- Read in December 2026 for *Diadema*: [Aminur Rahman, Yusoff & Arshad 2015][rahm], Iran. J. Fish. Sci. 14, 409–424; [Vafidis et al. 2021][vafi], J. Biol. Res. (Thessaloniki) 28, 11; [Burhanuddin et al. 2025][burh], Biodiversitas 26, 2936–2945; [Tuya, Martin & Luque 2004][tuya], Helgol. Mar. Res. 58, 26–31; [bioerosion by urchins in the Red Sea][bioe]
- Abstract: [Seymour et al. 2013][seym], Aquaculture 400–401, 6–13; [Moriarty 1982][mori], Aust. J. Mar. Freshw. Res. 33, 255–263; [Inorganic carbon turnover caused by digestion of carbonate sands and metabolic activity of holothurians][otr], Estuar. Coast. Shelf Sci. 133, 217–223

[rahm]: https://core.ac.uk/download/158458892.pdf
[vafi]: https://jbiolres.biomedcentral.com/articles/10.1186/s40709-021-00142-9
[burh]: https://smujo.id/biodiv/article/download/20854/8676/1170123
[tuya]: https://accedacris.ulpgc.es/bitstream/10553/49627/1/Patterns_nocturnal_movement.pdf
[bioe]: https://scispace.com/pdf/echinoid-bioerosion-as-a-major-structuring-force-of-red-sea-mvy73l8y8e.pdf
[dwor]: https://pmc.ncbi.nlm.nih.gov/articles/PMC5904309
[toha]: https://www.vliz.be/imisdocs/publications/ocrd/305475.pdf
[west]: https://peerj.com/articles/1235
[seym]: https://doi.org/10.1016/j.aquaculture.2013.02.030
[barr]: https://peerj.com/articles/16113/
[neil]: https://dlnr.hawaii.gov/ais/files/2020/06/peerj-5332.pdf
[eber]: https://core.ac.uk/download/5094046.pdf
[webb]: https://scholarworks.wm.edu/server/api/core/bitstreams/0289c239-49b8-4562-b0bc-302faf48e18e/content
[otr]: https://www.osti.gov/biblio/1107485-inorganic-carbon-turnover-caused-digestion-carbonate-sands-metabolic-activity-holothurians
[mori]: https://doi.org/10.1071/MF9820255
[koda]: https://www.jircas.go.jp/sites/default/files/publication/jarq/49-01-11_79-84_KODAMA_0.pdf
[pier]: https://pmc.ncbi.nlm.nih.gov/articles/PMC9293300
[purc]: https://link.springer.com/article/10.1007/s00338-023-02413-4
[lee]: https://peerj.com/articles/4773
